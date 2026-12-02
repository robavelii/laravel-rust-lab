use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("conferences", |table| {
            table.timestamp("cfp_closed_at").nullable();
        })
        .await
}
