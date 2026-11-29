# masamune-whisker-messaging-firebase

Firebase Cloud Messaging (FCM) implementation of `masamune-whisker-messaging` for iOS and Android, including a CNG plugin (`MasamuneFirebaseMessaging`) that configures the iOS `aps-environment` entitlement, the `remote-notification` background mode and, optionally, the Time Sensitive entitlement (`time_sensitive`) and bundled notification sounds (`notification_sound`, copied to the iOS bundle root and Android `res/raw`).
