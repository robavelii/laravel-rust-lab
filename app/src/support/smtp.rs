use laravel::mail::{Address, Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::AsyncSmtpTransport;
use lettre::{AsyncTransport, Message, Tokio1Executor};

/// Plain SMTP delivery, used locally against Mailpit. Laravel Rust ships no SMTP transport...
pub struct SmtpTransport {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(host: &str, port: u16) -> Self {
        Self {
            mailer: AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
                .port(port)
                .build(),
        }
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mut message = Message::builder().from(mailbox(email.from())?).subject(email.subject());

        for address in email.to() {
            message = message.to(mailbox(address)?);
        }
        for address in email.cc() {
            message = message.cc(mailbox(address)?);
        }
        for address in email.bcc() {
            message = message.bcc(mailbox(address)?);
        }

        let message = message.multipart(MultiPart::alternative_plain_html(
            email.text().unwrap_or_default().to_owned(),
            email.html().unwrap_or_default().to_owned(),
        ))?;

        let response = self.mailer.send(message).await?;

        Ok(SentMessage::new(response.message().collect::<Vec<_>>().join(" ")))
    }
}

fn mailbox(address: &Address) -> laravel::Result<Mailbox> {
    let email = address.email().parse()?;

    Ok(Mailbox::new(address.name().map(ToOwned::to_owned), email))
}
