use laravel::config::Config;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};

use crate::access::Verifier;
use crate::config::access::Access;
use crate::http::middleware::HandleInertiaRequests;
use crate::http::middleware::security::{request_log, require_access, same_site_writes, security_headers};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_services(|app| {
            app.singleton(async |app| Ok(Verifier::new(app.config().section::<Access>())));
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .routes(routes::bare::routes);
        })
        .with_middleware(|middleware, config| {
            // nginx on the same host is the only proxy whose X-Forwarded-* are believed...
            middleware.trust_proxies(["127.0.0.1/32", "::1/128"]);
            middleware.trust_hosts(trusted_hosts(config));

            middleware
                .remove::<SecurityHeaders>()
                .prepend(security_headers)
                .prepend(request_log)
                .append(require_access)
                .append(same_site_writes);

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}

/// The public host of APP_URL, and the loopback names nginx and the health checks use.
fn trusted_hosts(config: &Config) -> Vec<String> {
    let mut hosts = vec!["127.0.0.1".to_owned(), "localhost".to_owned()];
    let url = config.app.url.to_string();
    let host = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
    let host = host.split(['/', ':']).next().unwrap_or_default();
    if !host.is_empty() && !hosts.iter().any(|known| known == host) {
        hosts.push(host.to_owned());
    }
    hosts
}
