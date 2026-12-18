#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use axum::Router;
    use habit_tracker::{app::*, db::POOL};
    use leptos::prelude::*;
    use leptos_axum::{generate_route_list, LeptosRoutes};

    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = sqlx::postgres::PgPoolOptions::new().max_connections(5).connect(&url).await.expect("db connect");
    sqlx::migrate!().run(&pool).await.expect("migrations");
    POOL.set(pool).ok();

    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let opts = conf.leptos_options;
    let routes = generate_route_list(App);
    let app = Router::new()
        .leptos_routes(&opts, routes, { let o = opts.clone(); move || shell(o.clone()) })
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(opts);
    println!("listening on http://{addr}");
    axum::serve(tokio::net::TcpListener::bind(&addr).await.unwrap(), app.into_make_service()).await.unwrap();
}
#[cfg(not(feature = "ssr"))]
fn main() {}
