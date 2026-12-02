use laravel::config::Env;
use laravel::testing::prelude::*;
use laravel_rust_teams::{Team, TeamsServiceProvider, current_team, switch_team};

fn app(personal_teams: &str) -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("TEAMS_PERSONAL_TEAMS", personal_teams),
        ]))
        .with_providers(|providers| {
            providers.add(TeamsServiceProvider);
        })
        .refresh_database()
        .create()
}

#[tokio::test]
async fn personal_team_membership_and_current_team() {
    app("true")
        .scope(async || {
            let personal = Team::create_personal(1, "Taylor Otwell").await?.unwrap();
            assert_eq!(personal.name, "Taylor's Team");
            assert!(personal.personal_team && !personal.can_delete());

            // No current team yet: falls back to (and switches to) the personal team.
            assert_eq!(current_team(1).await?.unwrap().id, personal.id);

            let acme = Team::create_owned(1, "Acme").await?;
            acme.add_user(2).await?;
            acme.add_user(2).await?; // idempotent
            acme.add_user(1).await?; // the owner needs no membership
            assert_eq!(acme.members().await?, vec![2]);
            assert_eq!(acme.all_users().await?, vec![2, 1]);
            assert!(acme.has_user(2).await? && !acme.has_user(3).await?);
            assert!(acme.can_update(1) && !acme.can_update(2) && acme.can_delete());

            assert!(switch_team(2, &acme).await?);
            assert!(
                !switch_team(3, &acme).await?,
                "outsiders can't switch to it"
            );
            assert_eq!(current_team(2).await?.unwrap().id, acme.id);
            let ids: Vec<i64> = Team::all_of(2).await?.iter().map(|t| t.id).collect();
            assert_eq!(ids, vec![acme.id]);

            acme.remove_user(2).await?;
            assert!(!acme.has_user(2).await?);
            assert!(
                current_team(2).await?.is_none(),
                "removal clears the current team"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn invitations_and_cascading_delete() {
    app("false")
        .scope(async || {
            assert!(
                Team::create_personal(1, "Taylor").await?.is_none(),
                "personal teams off"
            );
            let acme = Team::create_owned(1, "Acme").await?;
            let invitation = acme.invite(" Ada@Example.com ").await?;
            assert_eq!(invitation.email, "ada@example.com");
            assert_eq!(acme.invite("ada@example.com").await?.id, invitation.id);

            let joined = invitation.accept(5).await?;
            assert_eq!(joined.id, acme.id);
            assert!(acme.has_user(5).await?);
            assert!(acme.invitations().await?.is_empty());

            switch_team(5, &acme).await?;
            let id = acme.id;
            acme.delete_cascade().await?;
            assert!(Team::find(id).await?.is_none());
            assert!(current_team(5).await?.is_none());
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
