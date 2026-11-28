//! Screens, one module per page. Identifiers used by the Maestro flows:
//!
//! | Screen | Identifier | Element |
//! |---|---|---|
//! | `/home` | `home_app_bar` | app bar title |
//! | `/home` | `home_count` | counter text |
//! | `/home` | `home_increment` | increment button |
//! | `/home` | `home_go_detail` | detail button |
//! | `/detail` | `detail_app_bar` | app bar title |
//! | `/detail` | `detail_message` | detail text |
//! | `/detail` | `detail_back` | back button |
//!
//! Texts follow the device language (`i18n.rs`); flows match them by identifier.

pub mod detail;
pub mod home;
