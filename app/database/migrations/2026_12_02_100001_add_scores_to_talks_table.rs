use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("talks", |table| {
            table.integer("review_count").default(0);
            table.integer("score_total").default(0);
            table.timestamp("confirmed_at").nullable();
        })
        .await?;

    db::query!(
        "UPDATE talks SET review_count = s.reviews, score_total = s.total
         FROM (SELECT talk_id, count(*) AS reviews, sum(score) AS total FROM reviews GROUP BY talk_id) s
         WHERE s.talk_id = talks.id"
    )
    .statement()
    .await?;

    Ok(())
}
