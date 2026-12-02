use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("reviews", |table| {
            table.id();
            table.foreign_id("talk_id").constrained().cascade_on_delete();
            table.foreign_id("reviewer_id").references("users").cascade_on_delete();
            table.small_integer("score");
            table.text("comment").nullable();
            table.timestamps();

            table.unique(["talk_id", "reviewer_id"]);
        })
        .await
}
