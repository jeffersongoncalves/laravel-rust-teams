use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("teams", |table| {
            table.id();
            table.big_integer("user_id").index();
            table.string("name");
            table.boolean("personal_team").default(false);
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("membership", |table| {
            table.id();
            table.big_integer("team_id").index();
            table.big_integer("user_id").index();
            table.timestamps();
            table.unique(["team_id", "user_id"]);
        })
        .await?;
    tx.schema()
        .create("team_invitations", |table| {
            table.id();
            table.big_integer("team_id").index();
            table.string("email");
            table.timestamps();
            table.unique(["team_id", "email"]);
        })
        .await?;
    // The PHP package adds users.current_team_id; a table of its own keeps the package from
    // depending on when the app creates `users`.
    tx.schema()
        .create("team_current", |table| {
            table.id();
            table.big_integer("user_id").unique();
            table.big_integer("team_id");
            table.timestamps();
        })
        .await?;
    Ok(())
}
