use laravel::prelude::*;

use crate::http::handlers::welcome;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    crate::routes::shell::routes(route);
    crate::crud::routes(route);
    crate::routes::pages::routes(route);
    crate::actions::routes(route);
    crate::inbox::routes(route);
    route.fallback(async || laravel::abort(404));
}
