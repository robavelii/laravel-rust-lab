use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("talks", |table| {
            table.string("slides_path").nullable();
            table.string("slides_sha256").length(64).nullable();
            table.big_integer("slides_size").nullable();
            table.string("slides_status").nullable();
            table.timestamp("slides_uploaded_at").nullable();
        })
        .await
}
