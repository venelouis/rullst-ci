use rullst::htmx::{HtmxRequest, render_page_with_lang};
use rullst::{
    Router, Server, html,
    response::{Html, IntoResponse},
    routes,
    server::Extension,
};

pub mod migrations;

// UI components (cargo rullst ui add).
mod ui;

use rullst::db::{Orm, RowSnapshot};

// 1. Define your database model using the built-in rullst-orm ORM!
#[derive(Debug, Clone, Orm)]
#[orm(table = "users")]
pub struct User {
    pub id: i32,
    pub name: String,
    // Remembers the loaded values, so `save()` writes only the columns this
    // record changed. Build new records with `snapshot: RowSnapshot::default()`.
    #[sqlx(skip)]
    pub snapshot: RowSnapshot,
}

async fn home(
    htmx: HtmxRequest,
    Extension(csrf_token): Extension<rullst::security::CsrfToken>,
) -> impl IntoResponse {
    let name = "Rullst";
    // ORM usage example: a one-row probe verifies availability without
    // reading the table or exposing database details.
    let db_status = match User::query().first().await {
        Ok(_) => "Database connected.".to_string(),
        Err(error) => {
            tracing::warn!(error = %error, "database status check failed");
            "Database unavailable.".to_string()
        }
    };

    let content = html! {
        <main class="rullst-starter flex flex-col items-center justify-center min-h-screen bg-slate-950 text-slate-100 p-6 font-sans">
            <div class="rullst-starter__content max-w-xl text-center space-y-6">
                <h1 class="rullst-starter__title text-5xl font-extrabold tracking-tight bg-gradient-to-r from-sky-400 via-indigo-400 to-purple-500 bg-clip-text text-transparent">
                    "Welcome to " {name}
                </h1>

                <p class="rullst-starter__lede text-slate-400 text-lg">
                    "A full-stack Rust framework focused on explicit security boundaries, maintainability, and measured speed."
                </p>

                <div class="rullst-starter__status inline-block px-4 py-2 bg-slate-900 border border-slate-800 rounded-lg text-sm text-sky-400 font-mono">
                    {db_status}
                </div>

                <div class="rullst-starter__card bg-slate-900/50 backdrop-blur-md p-6 rounded-xl border border-slate-800 space-y-4">
                    <h2 class="text-xl font-bold text-slate-200">"HTMX Reactive Counter"</h2>
                    <div id="counter-box" class="rullst-starter__counter-box flex flex-col items-center gap-3">
                        <form method="post" action="/clicked" hx-post="/clicked" hx-target="#counter-box" hx-swap="outerHTML">
                            <input type="hidden" name="_token" value={csrf_token.as_str()} />
                            <button type="submit" id="counter-button" class="rullst-starter__button px-6 py-2.5 bg-gradient-to-r from-sky-500 to-indigo-600 hover:from-sky-400 hover:to-indigo-500 text-white font-medium rounded-lg shadow-lg hover:shadow-indigo-500/20 active:scale-95 transition duration-150 ease-in-out cursor-pointer">
                            "Click here to increment"
                            </button>
                        </form>
                        <p class="rullst-starter__count text-sm text-slate-400">"Clicks received on server: 0"</p>
                    </div>
                </div>
            </div>
        </main>
    };

    // The page is written in English; plain `render_page` declares Portuguese.
    render_page_with_lang(&htmx, "en", "Welcome to Rullst", content)
}

// State for counter
use std::sync::atomic::{AtomicUsize, Ordering};
static CLICK_COUNT: AtomicUsize = AtomicUsize::new(0);

// Reactive HTMX endpoint. The button keeps its id so that htmx returns
// keyboard focus to it after swapping the fragment.
async fn clicked(
    Extension(csrf_token): Extension<rullst::security::CsrfToken>,
) -> impl IntoResponse {
    let current_clicks = CLICK_COUNT.fetch_add(1, Ordering::SeqCst) + 1;

    Html(html! {
        <div id="counter-box" class="rullst-starter__counter-box flex flex-col items-center gap-3">
            <form method="post" action="/clicked" hx-post="/clicked" hx-target="#counter-box" hx-swap="outerHTML">
                <input type="hidden" name="_token" value={csrf_token.as_str()} />
                <button type="submit" id="counter-button" class="rullst-starter__button px-6 py-2.5 bg-gradient-to-r from-sky-500 to-indigo-600 hover:from-sky-400 hover:to-indigo-500 text-white font-medium rounded-lg shadow-lg hover:shadow-indigo-500/20 active:scale-95 transition duration-150 ease-in-out cursor-pointer">
                    "Click here to increment"
                </button>
            </form>
            <p class="rullst-starter__count text-sm text-emerald-400 font-medium">"Clicks received on server: " {current_clicks.to_string()}</p>
        </div>
    })
}


const PIX: &str = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-42665544000052040000530398654040.015802BR5913FULANO DE TAL6008BRASILIA62070503***63041D3D";
async fn customer(masking: Option<Extension<rullst::security::PiiMasking>>) -> impl IntoResponse {
    Html(format!("<p>ana@example.com 4111 1111 1111 1111 extension={}</p>", masking.is_some()))
}
async fn customer_json() -> impl IntoResponse { rullst::web::axum::Json(serde_json::json!({"card": "4111111111111111", "id": 1234567890123456_u64})) }
async fn pix(masking: Option<Extension<rullst::security::PiiMasking>>) -> impl IntoResponse {
    Html(html! { <textarea readonly>{PIX}</textarea><p>{format!("extension={}", masking.is_some())}</p> })
}
async fn pix_json() -> impl IntoResponse { rullst::web::axum::Json(serde_json::json!({"code": PIX})) }
fn router() -> Router {
    use rullst::middleware::from_fn;
    use rullst::security::pii_masking_middleware;

    let customers = routes![get("/" => home), post("/clicked" => clicked), get("/customer" => customer), get("/customer.json" => customer_json)];
    let pix_checkout = routes![get("/pix" => pix), get("/pix.json" => pix_json)];
    let customers = customers.nest("/admin", routes![get("/customer" => customer)]);
    let masked = customers.layer(from_fn(pii_masking_middleware)).route("/late", rullst::routing::get(customer));
    let app = masked.merge_axum(pix_checkout.into_axum()); // not masked
    app.merge_axum(rullst::health::health_router())
}

#[rullst::runtime::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Intercept Artisan commands (e.g. cargo rullst db:migrate) before starting server
    rullst::artisan!(crate::migrations::get_migrations());

    #[cfg(debug_assertions)]
    {
        rullst::runtime::spawn(async {
            if let Err(error) = rullst::studio::run_studio(5555).await {
                eprintln!("Rullst Studio could not start: {error}");
            }
        });
        println!("Rullst Studio running on http://127.0.0.1:5555");
    }

    Server::new(router())
        .with_migrations(crate::migrations::get_migrations())
        // Production monitoring is off. To serve the read-only
        // `GET /_rullst/monitor/v1` document, uncomment the next lines and set
        // RULLST_MONITOR_TOKENS (see .env.example); without a token nothing is
        // mounted. Guide: https://rullst.github.io/Rullst/book/production-monitoring.html
        // .with_monitor(
        //     rullst::monitor::Monitor::new()
        //         .with_application(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")),
        // )
        .run(3000)
        .await?;

    Ok(())
}

// Security checks against `router()`; run them with `cargo test`.

