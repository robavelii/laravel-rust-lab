use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("conferences", |table| {
            table.id();
            table.foreign_id("organizer_id").references("users").cascade_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.date("starts_on");
            table.timestamp("cfp_closes_at");
            table.timestamps();
        })
        .await
}
