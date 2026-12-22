//! A page that is no one's home: its mark is a comment.

// #[laravel::auth::page(home)]
pub async fn show() -> Drawn {
    page(TillPage {})
}
