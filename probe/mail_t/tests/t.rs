use rullst_mail::{LogDriver,MailDriver,Message};
#[tokio::test] async fn quiet(){LogDriver.send(&Message::new().from("a@example.com").to("b@example.com").subject("S").text("B")).await.unwrap();
 use tracing_subscriber::layer::SubscriberExt;let s=tracing_subscriber::registry().with(rullst_core::telemetry::RedactPersonalDataLayer);tracing::subscriber::with_default(s,||tracing::info!(password="x","in"));}
