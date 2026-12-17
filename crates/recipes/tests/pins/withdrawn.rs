//! The commands that wrote React: each is refused, and says which ticket
//! brings it back.

use crate::support;

#[test]
fn a_withdrawn_command_names_its_ticket() -> Result<(), String> {
    let app = support::scratch("withdrawn", &support::seed())?;
    let cases: [(&[&str], &str); 5] = [
        (&["new", "shop", "--no-install"], "TICKET-068"),
        (&["make:list", "Todo", "--entity", "Task"], "TICKET-067"),
        (
            &["make:members", "Staff", "--access", "admin"],
            "TICKET-067",
        ),
        (&["make:vibe", "Overview"], "TICKET-069"),
        (&["vibe", "check"], "TICKET-069"),
    ];
    for (command, ticket) in cases {
        support::refused(&app, command, &[ticket])?;
    }
    Ok(())
}
