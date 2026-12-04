use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn user_computes_full_name_from_first_and_last_name(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        first_name: "Ada",
        last_name: "Lovelace",
    })
    .await?;

    assert_eq!(user.name(), "Ada Lovelace");
    app.assert_database_has(
        "users",
        json!({
            "id": user.id,
            "first_name": "Ada",
            "last_name": "Lovelace",
        }),
    )
    .await;

    let first_only = create!(User::factory() {
        first_name: "  Cher ",
        last_name: "",
    })
    .await?;
    assert_eq!(first_only.name(), "Cher");

    let last_only = create!(User::factory() {
        first_name: "   ",
        last_name: "Prince",
    })
    .await?;
    assert_eq!(last_only.name(), "Prince");

    Ok(())
}
