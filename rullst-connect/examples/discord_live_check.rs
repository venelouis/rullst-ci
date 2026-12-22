//! Manual check of the Discord provider against a real Discord account.
//!
//! Reads `LOGIN_CHECK_ID` and `LOGIN_CHECK_SECRET`, serves
//! `http://localhost:3000` and prints one line per check. It never prints the
//! secret, a token, the user's name, id or e-mail address.
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use rullst_connect::challenge::{
    ChallengeCookie, LoginError, LoginOptions, MemoryChallengeStore, begin_login, finish_login,
};
use rullst_connect::error::ConnectError;
use rullst_connect::extractors::AuthCallback;
use rullst_connect::provider::{ExchangeParams, Provider};
use rullst_connect::providers::DiscordProvider;
use rullst_connect::user::ConnectUser;
use secrecy::ExposeSecret;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const CALLBACK: &str = "http://localhost:3000/auth/discord/callback";
type AnyError = Box<dyn std::error::Error>;

#[derive(Default)]
struct Progress {
    first_id: Option<String>,
    logins: u8,
    cancelled: bool,
    failures: u32,
}

struct App {
    store: MemoryChallengeStore,
    provider: DiscordProvider,
    cookie: ChallengeCookie,
    progress: Mutex<Progress>,
    done: tokio::sync::Notify,
}

impl App {
    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Prints one result and returns it as a list item for the page.
    fn check(&self, name: &str, result: Result<String, String>) -> String {
        let line = match result {
            Ok(detail) if detail.is_empty() => format!("OK    {name}"),
            Ok(detail) => format!("OK    {name}: {detail}"),
            Err(detail) => {
                self.progress().failures += 1;
                format!("ERRO  {name}: {detail}")
            }
        };
        println!("{line}");
        format!("<li>{}</li>", escape(&line))
    }
}

/// The operation must be refused by Discord with one of these codes.
fn refused<T>(outcome: Result<T, ConnectError>, codes: &[&str]) -> Result<String, String> {
    match outcome {
        Ok(_) => Err("foi aceito, mas deveria ser recusado".into()),
        Err(ConnectError::ProviderApiError { code, .. }) if codes.contains(&code.as_str()) => {
            Ok(format!("recusado ({code})"))
        }
        Err(error) => Err(format!("recusado, mas com um erro inesperado: {error}")),
    }
}

fn accepted<T>(outcome: Result<T, ConnectError>) -> Result<String, String> {
    outcome.map(|_| String::new()).map_err(|e| e.to_string())
}

fn same_id(expected: &str, outcome: Result<ConnectUser, ConnectError>) -> Result<String, String> {
    match outcome {
        Ok(user) if user.id == expected => Ok("mesma conta".into()),
        Ok(_) => Err("veio outra conta".into()),
        Err(error) => Err(error.to_string()),
    }
}

#[tokio::main]
async fn main() -> Result<(), AnyError> {
    let id = std::env::var("LOGIN_CHECK_ID")?;
    let secret = std::env::var("LOGIN_CHECK_SECRET")?;
    let app = Arc::new(App {
        store: MemoryChallengeStore::new(100)?,
        provider: DiscordProvider::try_new(id.clone(), secret.into(), CALLBACK)?,
        cookie: ChallengeCookie::new("/auth/discord", false)?,
        progress: Mutex::default(),
        done: tokio::sync::Notify::new(),
    });

    // Before the browser opens: a made-up code tells whether the credentials
    // themselves are accepted.
    let bogus = || ExchangeParams::new("rullst-invalid-code");
    let outcome = app.provider.get_user(bogus()).await;
    if let Err(ConnectError::ProviderApiError { code, .. }) = &outcome
        && matches!(code.as_str(), "invalid_client" | "HTTP_401")
    {
        println!("ERRO  o Discord não aceitou o Client ID ou o Client Secret; confira os dois");
        std::process::exit(2);
    }
    app.check(
        "código de login inventado",
        refused(outcome, &["invalid_grant"]),
    );
    let wrong = DiscordProvider::try_new(id, "wrong-secret".to_string().into(), CALLBACK)?;
    app.check(
        "Client Secret errado",
        refused(
            wrong.get_user(bogus()).await,
            &["invalid_client", "HTTP_401"],
        ),
    );

    let router = Router::new()
        .route("/", get(index))
        .route("/auth/discord", get(start))
        .route("/auth/discord/callback", get(finish))
        .with_state(app.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("PRONTO abra http://localhost:3000 no navegador");
    let waiter = app.clone();
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            waiter.done.notified().await;
            tokio::time::sleep(Duration::from_secs(2)).await;
        })
        .await?;
    let failures = app.progress().failures;
    println!("RESUMO {failures} erro(s)");
    if failures > 0 {
        std::process::exit(1);
    }
    Ok(())
}

async fn index(State(app): State<Arc<App>>) -> Response {
    page(StatusCode::OK, next_step(&app))
}

/// What is still to do, as the bottom of every page.
fn next_step(app: &App) -> String {
    let (logins, cancelled) = {
        let progress = app.progress();
        (progress.logins, progress.cancelled)
    };
    let (text, button) = match (logins, cancelled) {
        (0, _) => (
            "Passo 1 de 3: entre com a sua conta e clique em <b>Autorizar</b>.",
            "Entrar com Discord",
        ),
        (1, _) => (
            "Passo 2 de 3: entre de novo e clique em <b>Autorizar</b>.",
            "Entrar outra vez",
        ),
        (_, false) => (
            "Passo 3 de 3: abra o Discord de novo, mas desta vez clique em <b>Cancelar</b>.",
            "Testar o cancelamento",
        ),
        _ => {
            app.done.notify_one();
            return "<h2>Terminou! Pode fechar esta página e voltar ao terminal.</h2>".into();
        }
    };
    format!("<p>{text}</p><p><a class=b href=\"/auth/discord\">{button}</a></p>")
}

async fn start(State(app): State<Arc<App>>) -> Response {
    match begin_login(&app.store, &app.provider, LoginOptions::oauth("discord")).await {
        Ok(redirect) => (
            StatusCode::SEE_OTHER,
            [
                (header::LOCATION, redirect.url().to_string()),
                (header::SET_COOKIE, redirect.set_cookie(&app.cookie)),
            ],
        )
            .into_response(),
        Err(error) => {
            let line = app.check("início do login", Err(error.to_string()));
            page(StatusCode::INTERNAL_SERVER_ERROR, line)
        }
    }
}

async fn finish(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    callback: AuthCallback,
) -> Response {
    let challenge = ChallengeCookie::read(
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok()),
    );
    let login = |id: Option<String>| {
        let (app, callback) = (app.clone(), callback.clone());
        async move {
            finish_login(
                &app.store,
                &app.provider,
                "discord",
                id.as_deref(),
                &callback,
            )
            .await
        }
    };
    let mut lines = String::new();
    // Another browser, without this browser's cookie, must not finish the login.
    let forged = match login(None).await {
        Err(LoginError::MissingChallenge) => Ok("recusada".to_string()),
        Err(error) => Err(format!("erro inesperado: {error}")),
        Ok(_) => Err("foi aceita".to_string()),
    };
    let outcome = login(challenge.clone()).await;
    let body = match outcome {
        Ok(completed) => {
            let (user, _) = completed.into_parts();
            lines += &app.check("resposta sem o cookie do navegador", forged);
            lines += &app.check(
                "mesma resposta usada duas vezes",
                match login(challenge).await {
                    Err(LoginError::Challenge(_)) => Ok("recusada".to_string()),
                    Err(error) => Err(format!("erro inesperado: {error}")),
                    Ok(_) => Err("foi aceita".to_string()),
                },
            );
            lines += &signed_in(&app, &user).await;
            let name = escape(&user.name);
            let email = escape(user.email.as_deref().unwrap_or("(não veio)"));
            let avatar = user
                .avatar_url
                .as_deref()
                .map(|url| format!("<img src=\"{}\" alt=\"\" width=96>", escape(url)))
                .unwrap_or_default();
            format!("<h2>Você entrou como {name}</h2><p>E-mail: {email}</p>{avatar}")
        }
        Err(LoginError::Denied(code)) => {
            lines += &app.check(
                "login cancelado",
                Ok(format!("tratado como recusa ({code})")),
            );
            app.progress().cancelled = true;
            "<h2>Login cancelado</h2>".to_string()
        }
        // The browser reloaded a page whose answer was already used.
        Err(LoginError::Challenge(_) | LoginError::MissingChallenge) => {
            "<h2>Esta resposta já foi usada</h2>".to_string()
        }
        Err(error) => {
            lines += &app.check("login", Err(error.to_string()));
            "<h2>O login falhou</h2>".to_string()
        }
    };
    let body = format!("{body}<ul>{lines}</ul>{}", next_step(&app));
    (
        [(header::SET_COOKIE, app.cookie.clear())],
        page(StatusCode::OK, body),
    )
        .into_response()
}

async fn signed_in(app: &App, user: &ConnectUser) -> String {
    let (login, first_id) = {
        let mut progress = app.progress();
        progress.logins += 1;
        let first = progress.first_id.get_or_insert_with(|| user.id.clone());
        let first = first.clone();
        (progress.logins, first)
    };
    let discord = &app.provider;
    let access = user.access_token.expose_secret();
    let mut lines = app.check(&format!("login {login}"), Ok(String::new()));
    if login > 1 {
        let same = first_id == user.id;
        lines += &app.check(
            "identificador igual ao do primeiro login",
            same.then(String::new).ok_or("mudou".into()),
        );
        lines += &app.check(
            "encerrar o acesso no Discord",
            accepted(discord.revoke_token(access).await),
        );
        lines += &app.check(
            "usar o acesso encerrado",
            refused(discord.get_user_from_token(access).await, &["HTTP_401"]),
        );
        return lines;
    }
    let numeric = !user.id.is_empty() && user.id.bytes().all(|b| b.is_ascii_digit());
    lines += &app.check(
        "identificador",
        numeric
            .then(|| "numérico".into())
            .ok_or("formato inesperado".into()),
    );
    let named = !user.name.is_empty();
    lines += &app.check("nome", named.then(String::new).ok_or("não veio".into()));
    lines += &app.check(
        "e-mail",
        match (&user.email, user.email_verified) {
            (Some(_), Some(true)) => Ok("veio, verificado".into()),
            (Some(_), Some(false)) => Ok("veio, marcado como não verificado".into()),
            (Some(_), None) => Err("veio sem dizer se é verificado".into()),
            (None, _) => Err("não veio".into()),
        },
    );
    lines += &app.check("foto", picture(user.avatar_url.as_deref()).await);
    let lifetime = user.expires_in.map(|s| format!("{s} segundos"));
    lines += &app.check("validade do acesso", lifetime.ok_or("não veio".into()));
    let Some(refresh) = &user.refresh_token else {
        return lines + &app.check("renovação do acesso", Err("não veio o código".into()));
    };
    let renewed = match discord.refresh_token(refresh.expose_secret()).await {
        Ok(renewed) => renewed,
        Err(error) => return lines + &app.check("renovação do acesso", Err(error.to_string())),
    };
    let changed = renewed.access_token.expose_secret() != access;
    lines += &app.check(
        "renovação do acesso",
        match (renewed.id == user.id, changed) {
            (true, true) => Ok("mesma conta, acesso novo".into()),
            (true, false) => Ok("mesma conta, o Discord repetiu o acesso".into()),
            (false, _) => Err("veio outra conta".into()),
        },
    );
    let renewed_access = renewed.access_token.expose_secret();
    lines += &app.check(
        "ler o perfil com o acesso renovado",
        same_id(&user.id, discord.get_user_from_token(renewed_access).await),
    );
    let last = renewed
        .refresh_token
        .as_ref()
        .unwrap_or(refresh)
        .expose_secret();
    lines += &app.check(
        "encerrar a renovação no Discord",
        accepted(discord.revoke_refresh_token(last).await),
    );
    lines += &app.check(
        "renovar depois de encerrar",
        refused(discord.refresh_token(last).await, &["invalid_grant"]),
    );
    lines
}

async fn picture(url: Option<&str>) -> Result<String, String> {
    let Some(url) = url else {
        return Ok("a conta não tem foto".into());
    };
    let response = reqwest::get(url)
        .await
        .map_err(|_| "não abriu".to_string())?;
    let image = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("image/"));
    if response.status().is_success() && image {
        Ok("abriu".into())
    } else {
        Err(format!("resposta {}", response.status()))
    }
}

fn page(status: StatusCode, body: String) -> Response {
    let html = format!(
        "<!doctype html><html lang=pt-BR><meta charset=utf-8><title>Teste do login</title>\
         <style>body{{font:18px sans-serif;max-width:40em;margin:3em auto;padding:0 1em}}\
         .b{{background:#5865f2;color:#fff;padding:.7em 1.2em;border-radius:8px;\
         text-decoration:none}}li{{font:14px monospace}}</style>\
         <h1>Teste do login com Discord</h1>{body}</html>"
    );
    (status, Html(html)).into_response()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
