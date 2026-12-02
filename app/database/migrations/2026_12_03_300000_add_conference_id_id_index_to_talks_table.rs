use laravel::db::AnyConnection;

// The programme pages a conference's talks by id. Without this index Postgres walks the
// whole primary key backwards and filters (~7k rows read per page on the bench data)...
pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("talks", |table| {
            table.index(["conference_id", "id"]).online();
        })
        .await
}
