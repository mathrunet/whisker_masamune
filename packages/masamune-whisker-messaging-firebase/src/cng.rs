//! CNG plugin that enables Push Notifications (`aps-environment`) on iOS, and optionally the Time
//! Sensitive entitlement and bundled notification sounds.
//!
//! ```ignore
//! use masamune_whisker_messaging_firebase::cng::MasamuneFirebaseMessaging;
//!
//! app.project_plugin::<MasamuneFirebaseMessaging>(|c| {
//!     c.aps_environment("production")
//!         .time_sensitive(true)
//!         .notification_sound("assets/sounds/favorite_bell.wav");
//! });
//! ```
//!
//! A notification sound is copied to the root of the iOS app bundle (name it in the `aps.sound`
//! of a push or with `NotificationOptions::sound` of `masamune-whisker-local-notification`) and to
//! `res/raw` of the Android app (name it with `NotificationChannel::sound`). iOS plays `.wav`,
//! `.caf` and `.aiff` files up to 30 seconds; the file name must be a valid Android resource name
//! (lowercase letters, digits and `_`).

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use whisker_plugin::PluginConfig;
use whisker_plugin::project::{
    AppleResource, ProjectContext, ProjectFile, ProjectIr, ProjectPath, ProjectPlugin,
    ProjectUpdate, PropertyListValue, Resource, ResourceKind,
};

/// iOS Push Notifications entitlement key.
pub const APS_ENVIRONMENT_ENTITLEMENT: &str = "aps-environment";

/// iOS Time Sensitive Notifications entitlement key.
pub const TIME_SENSITIVE_ENTITLEMENT: &str = "com.apple.developer.usernotifications.time-sensitive";

/// Settings of [`MasamuneFirebaseMessaging`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MasamuneFirebaseMessagingConfig {
    /// `development` or `production` (default).
    pub aps_environment: String,
    /// Adds `remote-notification` to `UIBackgroundModes` on iOS (default `true`).
    pub remote_notification_background_mode: bool,
    /// Adds the Time Sensitive Notifications entitlement on iOS (default `false`). Push payloads
    /// with `interruption-level: time-sensitive` and local notifications with
    /// `InterruptionLevel::TimeSensitive` need it.
    pub time_sensitive: bool,
    /// App-relative sound files bundled for notifications (see the module documentation).
    pub notification_sounds: Vec<String>,
}

impl Default for MasamuneFirebaseMessagingConfig {
    fn default() -> Self {
        Self {
            aps_environment: "production".into(),
            remote_notification_background_mode: true,
            time_sensitive: false,
            notification_sounds: Vec::new(),
        }
    }
}

impl MasamuneFirebaseMessagingConfig {
    pub fn aps_environment(&mut self, environment: impl Into<String>) -> &mut Self {
        self.aps_environment = environment.into();
        self
    }

    pub fn remote_notification_background_mode(&mut self, enabled: bool) -> &mut Self {
        self.remote_notification_background_mode = enabled;
        self
    }

    pub fn time_sensitive(&mut self, enabled: bool) -> &mut Self {
        self.time_sensitive = enabled;
        self
    }

    /// Bundles the app-relative sound file `path` for notifications.
    pub fn notification_sound(&mut self, path: impl Into<String>) -> &mut Self {
        self.notification_sounds.push(path.into());
        self
    }
}

/// The file name of a notification sound, checked to be a valid Android raw resource.
fn sound_file_name(path: &str) -> Result<&str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (base, extension) = name.rsplit_once('.').with_context(|| {
        format!("masamune-whisker-messaging-firebase: `{path}` has no extension")
    })?;
    ensure!(
        !base.is_empty()
            && base.starts_with(|c: char| c.is_ascii_lowercase())
            && base
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
        "masamune-whisker-messaging-firebase: notification sound `{name}` must be lowercase letters, digits and `_`"
    );
    ensure!(
        matches!(extension, "wav" | "caf" | "aiff" | "aif"),
        "masamune-whisker-messaging-firebase: notification sound `{name}` must be .wav, .caf or .aiff"
    );
    Ok(name)
}

impl PluginConfig for MasamuneFirebaseMessagingConfig {
    const NAME: &'static str = "masamune-whisker-messaging-firebase";
}

/// The plugin. Register it with `app.project_plugin::<MasamuneFirebaseMessaging>(|c| …)`.
pub struct MasamuneFirebaseMessaging;

impl ProjectPlugin for MasamuneFirebaseMessaging {
    type Config = MasamuneFirebaseMessagingConfig;

    fn validate(&self, config: &Self::Config) -> Result<()> {
        ensure!(
            matches!(
                config.aps_environment.as_str(),
                "development" | "production"
            ),
            "masamune-whisker-messaging-firebase: aps_environment must be `development` or `production`"
        );
        for path in &config.notification_sounds {
            sound_file_name(path)?;
        }
        Ok(())
    }

    fn contribute(&self, context: &ProjectContext, config: &Self::Config) -> Result<ProjectUpdate> {
        self.validate(config)?;
        let ios = match &context.project {
            ProjectIr::Ios(ios) => ios,
            ProjectIr::Android(android) if !config.notification_sounds.is_empty() => {
                let mut android = android.clone();
                let directory = android
                    .modules
                    .get(&android.application)
                    .map(|module| module.directory.as_str().to_owned())
                    .unwrap_or_else(|| "app".into());
                for path in &config.notification_sounds {
                    let name = sound_file_name(path)?;
                    android.files.insert(
                        ProjectPath::new(format!("{directory}/src/main/res/raw/{name}"))?,
                        ProjectFile::AppFile {
                            source: ProjectPath::new(path.clone())?,
                        },
                    );
                }
                return Ok(ProjectUpdate::Replace {
                    project: Box::new(ProjectIr::Android(android)),
                    reason: "Bundle notification sounds on Android".into(),
                });
            }
            _ => return Ok(ProjectUpdate::Keep),
        };
        let mut ios = ios.clone();
        let mut sound_files = Vec::new();
        for path in &config.notification_sounds {
            let name = sound_file_name(path)?;
            let staged = ProjectPath::new(format!("NotificationSounds/{name}"))?;
            ios.apple.files.insert(
                staged.clone(),
                ProjectFile::AppFile {
                    source: ProjectPath::new(path.clone())?,
                },
            );
            sound_files.push(AppleResource::Copy {
                resource: Resource {
                    source: staged,
                    destination: ProjectPath::new(name)?,
                    kind: ResourceKind::File,
                },
            });
        }
        let target = ios
            .apple
            .targets
            .get_mut(&ios.apple.application)
            .context("masamune-whisker-messaging-firebase: main iOS application is missing")?;
        target.entitlements.insert(
            APS_ENVIRONMENT_ENTITLEMENT.into(),
            PropertyListValue::String(config.aps_environment.clone()),
        );
        if config.time_sensitive {
            target.entitlements.insert(
                TIME_SENSITIVE_ENTITLEMENT.into(),
                PropertyListValue::Boolean(true),
            );
        }
        target.resources.extend(sound_files);
        if config.remote_notification_background_mode {
            let PropertyListValue::Array(modes) = target
                .info_plist
                .entry("UIBackgroundModes".into())
                .or_insert_with(|| PropertyListValue::Array(Vec::new()))
            else {
                bail!("UIBackgroundModes must be an array");
            };
            let remote = PropertyListValue::String("remote-notification".into());
            if !modes.contains(&remote) {
                modes.push(remote);
            }
        }
        Ok(ProjectUpdate::Replace {
            project: Box::new(ProjectIr::Ios(ios)),
            reason: "Enable Push Notifications (FCM) on iOS".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use whisker_plugin::project::{AppleTarget, IosProjectIr};

    #[test]
    fn adds_aps_entitlement_and_background_mode_on_ios() {
        let mut ios = IosProjectIr::default();
        ios.apple.application = "App".into();
        ios.apple
            .targets
            .insert("App".into(), AppleTarget::default());
        let context = ProjectContext {
            project: ProjectIr::Ios(ios),
            app_crate_dir: None,
        };
        let mut config = MasamuneFirebaseMessagingConfig::default();
        config.aps_environment("development");
        let ProjectUpdate::Replace { project, .. } = MasamuneFirebaseMessaging
            .contribute(&context, &config)
            .unwrap()
        else {
            panic!("expected a replacement")
        };
        let ProjectIr::Ios(ios) = *project else {
            panic!("expected iOS")
        };
        let target = &ios.apple.targets["App"];
        assert_eq!(
            target.entitlements[APS_ENVIRONMENT_ENTITLEMENT],
            PropertyListValue::String("development".into())
        );
        assert_eq!(
            target.info_plist["UIBackgroundModes"],
            PropertyListValue::Array(vec![PropertyListValue::String(
                "remote-notification".into()
            )])
        );

        let mut bad = MasamuneFirebaseMessagingConfig::default();
        bad.aps_environment("staging");
        assert!(MasamuneFirebaseMessaging.validate(&bad).is_err());

        let android = ProjectContext {
            project: ProjectIr::Android(Box::default()),
            app_crate_dir: None,
        };
        assert!(matches!(
            MasamuneFirebaseMessaging
                .contribute(&android, &MasamuneFirebaseMessagingConfig::default())
                .unwrap(),
            ProjectUpdate::Keep
        ));
    }

    #[test]
    fn adds_time_sensitive_and_bundles_sounds() {
        let mut ios = IosProjectIr::default();
        ios.apple.application = "App".into();
        ios.apple
            .targets
            .insert("App".into(), AppleTarget::default());
        let mut config = MasamuneFirebaseMessagingConfig::default();
        config
            .time_sensitive(true)
            .notification_sound("assets/sounds/favorite_bell.wav");
        let context = ProjectContext {
            project: ProjectIr::Ios(ios),
            app_crate_dir: None,
        };
        let ProjectUpdate::Replace { project, .. } = MasamuneFirebaseMessaging
            .contribute(&context, &config)
            .unwrap()
        else {
            panic!("expected a replacement")
        };
        let ProjectIr::Ios(ios) = *project else {
            panic!("expected iOS")
        };
        let target = &ios.apple.targets["App"];
        assert_eq!(
            target.entitlements[TIME_SENSITIVE_ENTITLEMENT],
            PropertyListValue::Boolean(true)
        );
        let staged = ProjectPath::new("NotificationSounds/favorite_bell.wav").unwrap();
        assert_eq!(
            ios.apple.files[&staged],
            ProjectFile::AppFile {
                source: ProjectPath::new("assets/sounds/favorite_bell.wav").unwrap()
            }
        );
        assert_eq!(
            target.resources,
            vec![AppleResource::Copy {
                resource: Resource {
                    source: staged,
                    destination: ProjectPath::new("favorite_bell.wav").unwrap(),
                    kind: ResourceKind::File,
                }
            }]
        );

        let android = ProjectContext {
            project: ProjectIr::Android(Box::default()),
            app_crate_dir: None,
        };
        let ProjectUpdate::Replace { project, .. } = MasamuneFirebaseMessaging
            .contribute(&android, &config)
            .unwrap()
        else {
            panic!("expected a replacement")
        };
        let ProjectIr::Android(android) = *project else {
            panic!("expected Android")
        };
        assert!(
            android
                .files
                .contains_key(&ProjectPath::new("app/src/main/res/raw/favorite_bell.wav").unwrap())
        );

        let mut bad = MasamuneFirebaseMessagingConfig::default();
        bad.notification_sound("assets/sounds/Favorite-Bell.wav");
        assert!(MasamuneFirebaseMessaging.validate(&bad).is_err());
        let mut bad = MasamuneFirebaseMessagingConfig::default();
        bad.notification_sound("assets/sounds/favorite_bell.mp3");
        assert!(MasamuneFirebaseMessaging.validate(&bad).is_err());
    }
}
