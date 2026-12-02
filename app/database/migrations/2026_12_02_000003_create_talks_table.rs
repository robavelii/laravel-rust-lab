use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("talks", |table| {
            table.id();
            table.foreign_id("conference_id").constrained().cascade_on_delete();
            table.foreign_id("speaker_id").references("users").cascade_on_delete();
            table.string("title");
            table.text("summary");
            table.string("level");
            table.string("format");
            table.string("status").default("draft");
            table.jsonb("tags").default("[]");
            table.timestamp("submitted_at").nullable();
            table.timestamp("decided_at").nullable();
            table.timestamps();

            table.index(["conference_id", "status", "id"]);
            table.index(["speaker_id", "id"]);
        })
        .await
}
