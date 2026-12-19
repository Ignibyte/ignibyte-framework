use laravel::foundation::ApplicationBuilder;
use laravel::{Application, model};

use crate::http::middleware::example_middleware;
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(crate::modules::providers)
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(crate::feeds::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(crate::page::errors)
        .with_middleware(|middleware, _| {
            middleware.prepend(crate::page::tessera::tessera);
            middleware.prepend(crate::http::middleware::content_security_policy);
            middleware.web(|web| {
                web.prepend(crate::http::middleware::one_at_a_time);
                web.append(crate::page::draw::draw);
                web.append(crate::http::middleware::server_timing::server_timing);
                web.append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
