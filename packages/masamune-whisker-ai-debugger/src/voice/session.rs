//! One voice input from the microphone button to the last committed transcript
//! (`AIDebugVoiceSession` of the Flutter package).
//!
//! SamuraiAI answers the token request with the provider chosen in its settings. For OpenAI it
//! issues an ephemeral key and the app streams 24 kHz PCM16 straight to the Realtime transcription
//! session (`gpt-live-transcribe`). For Google Cloud Vertex AI it issues a one-time ticket for its
//! `/ws/speech-live` relay and the app streams 16 kHz PCM16 as `realtimeInput`
//! (`gemini-3.5-transcribe-live`). The microphone is captured with
//! `masamune-whisker-audio-capture`.

use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::future::LocalBoxFuture;
use futures_util::{FutureExt, StreamExt};
use masamune_whisker_audio_capture::{
    AudioCapture, AudioCaptureEvent, AudioCaptureOptions, NativeError, is_permission_denied,
};

use super::core::{Output, VoiceCore};
use super::platform::{Socket, SocketEvent, now_ms, sleep};
use super::protocol::{CHUNK_MS, token_error_message};
use crate::controller::AiDebugController;

const TICK: Duration = Duration::from_millis(250);

/// Progress of a voice input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum VoiceState {
    Idle,
    /// Issuing the token, asking for the microphone and connecting.
    Connecting,
    Recording,
    /// Waiting for the final committed transcript.
    Stopping,
}

/// Where a session reports to. Every callback runs on the UI thread.
#[derive(Clone)]
pub(crate) struct VoiceCallbacks {
    pub(crate) state: Rc<dyn Fn(VoiceState)>,
    pub(crate) partial: Rc<dyn Fn(String)>,
    pub(crate) committed: Rc<dyn Fn(String)>,
    pub(crate) error: Rc<dyn Fn(String)>,
}

enum Event {
    Audio(Vec<u8>),
    AudioFailed(String),
    Socket(SocketEvent),
    Tick,
    Stop,
    Cancel,
}

/// Controls a running session. Dropping it cancels the session.
pub(crate) struct VoiceHandle {
    sender: UnboundedSender<Event>,
}

impl VoiceHandle {
    /// Commits the remaining audio and waits for the last transcript.
    pub(crate) fn stop(&self) {
        let _ = self.sender.unbounded_send(Event::Stop);
    }

    /// Closes everything without waiting.
    pub(crate) fn cancel(&self) {
        let _ = self.sender.unbounded_send(Event::Cancel);
    }
}

impl Drop for VoiceHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Starts a session on the controller's task spawner (attached by the overlay).
pub(crate) fn start(controller: &AiDebugController, callbacks: VoiceCallbacks) -> VoiceHandle {
    let (sender, receiver) = unbounded();
    let session = Session {
        controller: controller.clone(),
        callbacks,
        sender: sender.clone(),
        receiver,
        backlog: VecDeque::new(),
    };
    (session.callbacks.state)(VoiceState::Connecting);
    controller.spawn(session.run());
    VoiceHandle { sender }
}

struct Session {
    controller: AiDebugController,
    callbacks: VoiceCallbacks,
    sender: UnboundedSender<Event>,
    receiver: UnboundedReceiver<Event>,
    /// Events taken out of the queue early (while stopping) and not handled yet.
    backlog: VecDeque<Event>,
}

impl Session {
    async fn run(mut self) {
        if let Err(message) = self.transcribe().await {
            (self.callbacks.error)(message);
        }
        (self.callbacks.partial)(String::new());
        (self.callbacks.state)(VoiceState::Idle);
    }

    /// Whether the user stopped or cancelled while connecting.
    fn interrupted(&mut self) -> bool {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                Event::Stop | Event::Cancel => return true,
                other => self.backlog.push_back(other),
            }
        }
        false
    }

    async fn transcribe(&mut self) -> Result<(), String> {
        let token = self
            .controller
            .speech_token()
            .await
            .map_err(|error| token_error_message(&error))?;
        if self.interrupted() {
            return Ok(());
        }

        let audio = self.sender.clone();
        let capture = AudioCapture::start(
            AudioCaptureOptions {
                sample_rate: token.sample_rate,
                chunk_ms: CHUNK_MS,
            },
            move |event| {
                let _ = audio.unbounded_send(match event {
                    AudioCaptureEvent::Chunk(pcm) => Event::Audio(pcm),
                    AudioCaptureEvent::Error(message) => Event::AudioFailed(message),
                });
            },
        )
        .await
        .map_err(|error| capture_error_message(&error))?;
        let mut capture = Some(capture);
        if self.interrupted() {
            return Ok(());
        }

        // The microphone runs while connecting; the core buffers what it hears.
        let socket_events = self.sender.clone();
        let controller = self.controller.clone();
        let mut socket = Socket::connect(
            &token.url,
            &token.protocols,
            move |event| {
                let _ = socket_events.unbounded_send(Event::Socket(event));
            },
            &move |future: LocalBoxFuture<'static, ()>| controller.spawn(future),
        )
        .await
        .map_err(|error| format!("音声認識サーバーへ接続できませんでした: {error}"))?;

        let ticks = self.sender.clone();
        self.controller.spawn(
            async move {
                loop {
                    sleep(TICK).await;
                    if ticks.unbounded_send(Event::Tick).is_err() {
                        break;
                    }
                }
            }
            .boxed_local(),
        );

        let mut core = VoiceCore::new(
            token.provider,
            token.sample_rate,
            token.session_update.clone(),
            token.client.clone(),
        );
        let mut outputs = core.connected(now_ms());
        (self.callbacks.state)(VoiceState::Recording);
        loop {
            match self.carry_out(&mut socket, outputs).await {
                Carried::Finish => break,
                // The text stayed the same for a while: stop as if the user did.
                Carried::AutoStop => {
                    outputs = self.stop(&mut core, &mut capture).await;
                    continue;
                }
                Carried::Continue => {}
            }
            let event = match self.backlog.pop_front() {
                Some(event) => event,
                None => match self.receiver.next().await {
                    Some(event) => event,
                    None => break,
                },
            };
            let now = now_ms();
            outputs = match event {
                Event::Audio(pcm) => core.audio(&pcm, now),
                Event::AudioFailed(message) => core.audio_failed(&message),
                Event::Socket(SocketEvent::Message(text)) => core.server(&text, now),
                Event::Socket(SocketEvent::Closed(reason)) => core.closed(reason),
                Event::Tick => core.tick(now),
                Event::Cancel => vec![Output::Finish],
                Event::Stop => self.stop(&mut core, &mut capture).await,
            };
        }
        drop(capture);
        socket.close().await;
        Ok(())
    }

    /// Stops the microphone and hands its remaining audio to the core (user stop and auto stop).
    async fn stop(
        &mut self,
        core: &mut VoiceCore,
        capture: &mut Option<AudioCapture>,
    ) -> Vec<Output> {
        if core.is_stopping() {
            return Vec::new();
        }
        (self.callbacks.state)(VoiceState::Stopping);
        let mut rest = Vec::new();
        if let Some(capture) = capture.take() {
            let tail = capture.stop().await.unwrap_or_default();
            // Chunks delivered before the stop result belong before its tail.
            while let Ok(event) = self.receiver.try_recv() {
                match event {
                    Event::Audio(pcm) => rest.extend_from_slice(&pcm),
                    other => self.backlog.push_back(other),
                }
            }
            rest.extend_from_slice(&tail);
        }
        core.stop(&rest, now_ms())
    }

    /// Carries out the core's outputs and tells how the session goes on.
    async fn carry_out(&mut self, socket: &mut Socket, outputs: Vec<Output>) -> Carried {
        for output in outputs {
            match output {
                Output::Send(text) => {
                    if let Err(error) = socket.send(text).await {
                        (self.callbacks.error)(format!(
                            "音声認識サーバーへ送信できませんでした: {error}"
                        ));
                        return Carried::Finish;
                    }
                }
                Output::Partial(text) => (self.callbacks.partial)(text),
                Output::Committed(text) => (self.callbacks.committed)(text),
                Output::Error(message) => (self.callbacks.error)(message),
                Output::AutoStop => return Carried::AutoStop,
                Output::Finish => return Carried::Finish,
            }
        }
        Carried::Continue
    }
}

/// What [`Session::carry_out`] leaves for the event loop.
enum Carried {
    Continue,
    /// The core asked to stop (auto stop); outputs after it are not produced.
    AutoStop,
    Finish,
}

fn capture_error_message(error: &NativeError) -> String {
    if is_permission_denied(error) {
        "マイクの使用が許可されていません。端末の設定でマイクを許可してください".into()
    } else {
        format!("音声入力でエラーが起きました: {error}")
    }
}
