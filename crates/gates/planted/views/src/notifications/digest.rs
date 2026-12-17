//! A mail is given its own fields alone.

#[derive(Serialize)]
#[mail(markdown, subject = "Yours", view = "mail.digest")]
pub struct Digest {
    open: u64,
}
