//! Routes of the app. The boot screen sits at `""` and opens the first screen.

use whisker_router::{RouteSet, routes};

use crate::boot::BootPage;
use crate::pages::detail::DetailPage;
use crate::pages::home::HomePage;

/// Path of the boot screen.
pub const BOOT: &str = "/";
/// Path of the first screen after boot.
pub const HOME: &str = "/home";
/// Path of the detail screen.
pub const DETAIL: &str = "/detail";

/// Every route of the app.
pub fn routes() -> RouteSet {
    routes! {
        Stack {
            Route(path: "", component: BootPage)
            Route(path: "home", component: HomePage)
            Route(path: "detail", component: DetailPage)
        }
    }
}
