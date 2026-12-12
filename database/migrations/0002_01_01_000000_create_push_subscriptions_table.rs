use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("push_subscriptions", |table| {
            table.id();
            table.text("endpoint");
            table.string("endpoint_hash").unique();
            table.string("p256dh");
            table.string("auth");
            table.timestamps();
        })
        .await
}
