//! Teams for Laravel for Rust: personal teams, memberships, invitations and a current team per
//! user, stored in the package's own tables.
//!
//! Users are referred to by their `i64` id, so the package works with any user model. Call
//! [`Team::create_personal`] right after creating a user (the PHP package did it in a model hook).

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::db::any;
use laravel::foundation::ServiceProvider;
use laravel::model::{create, model, update};
use laravel::time::Timestamp;

/// Package config. `TEAMS_PERSONAL_TEAMS`, default true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamsConfig {
    /// When false, [`Team::create_personal`] does nothing and returns `None`.
    pub personal_teams: bool,
}

impl Default for TeamsConfig {
    fn default() -> Self {
        Self {
            personal_teams: true,
        }
    }
}

/// A team, owned by `user_id`.
#[model]
pub struct Team {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[default]
    pub personal_team: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A user's membership of a team (the owner has none: owning is enough).
#[model(table = "membership")]
pub struct Membership {
    pub id: i64,
    pub team_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// An invitation to join a team, by email.
#[model]
pub struct TeamInvitation {
    pub id: i64,
    pub team_id: i64,
    pub email: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The team a user is working in.
#[model(table = "team_current")]
pub struct CurrentTeam {
    pub id: i64,
    pub user_id: i64,
    pub team_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Team {
    /// Create a team owned by `owner`.
    ///
    /// # Errors
    ///
    /// When the insert fails.
    pub async fn create_owned(owner: i64, name: &str) -> laravel::Result<Self> {
        create!(Team {
            user_id: owner,
            name: name.to_owned(),
        })
        .await
    }

    /// Create `user`'s personal team, named `"{first name}'s Team"`. `None` when personal teams
    /// are off.
    ///
    /// # Errors
    ///
    /// When the insert fails.
    pub async fn create_personal(user: i64, user_name: &str) -> laravel::Result<Option<Self>> {
        if !laravel::config::config()
            .section::<TeamsConfig>()
            .personal_teams
        {
            return Ok(None);
        }
        let first = user_name.split(' ').next().unwrap_or_default();
        create!(Team {
            user_id: user,
            name: format!("{first}'s Team"),
            personal_team: true,
        })
        .await
        .map(Some)
    }

    /// Teams `user` owns.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn owned_by(user: i64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::user_id.eq(user))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// `user`'s personal team.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn personal_of(user: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(user))
            .filter(Self::personal_team.eq(true))
            .first()
            .await
    }

    /// Teams `user` owns or is a member of.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn all_of(user: i64) -> laravel::Result<Vec<Self>> {
        let member_of = Membership::query()
            .filter(Membership::user_id.eq(user))
            .pluck(Membership::team_id)
            .await?;
        Self::query()
            .filter(any([Self::user_id.eq(user), Self::id.is_in(member_of)]))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    #[must_use]
    pub const fn is_owned_by(&self, user: i64) -> bool {
        self.user_id == user
    }

    /// Whether `user` owns the team or is a member.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn has_user(&self, user: i64) -> laravel::Result<bool> {
        if self.is_owned_by(user) {
            return Ok(true);
        }
        Membership::query()
            .filter(Membership::team_id.eq(self.id))
            .filter(Membership::user_id.eq(user))
            .exists()
            .await
    }

    /// Member ids (without the owner).
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn members(&self) -> laravel::Result<Vec<i64>> {
        Membership::query()
            .filter(Membership::team_id.eq(self.id))
            .order_by(Membership::id.asc())
            .pluck(Membership::user_id)
            .await
    }

    /// The owner plus every member.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn all_users(&self) -> laravel::Result<Vec<i64>> {
        let mut users = self.members().await?;
        if !users.contains(&self.user_id) {
            users.push(self.user_id);
        }
        Ok(users)
    }

    /// Add `user` as a member. Adding the owner or an existing member does nothing.
    ///
    /// # Errors
    ///
    /// When the insert fails.
    pub async fn add_user(&self, user: i64) -> laravel::Result<()> {
        if !self.has_user(user).await? {
            create!(Membership {
                team_id: self.id,
                user_id: user,
            })
            .await?;
        }
        Ok(())
    }

    /// Remove `user`'s membership, and clear their current team when it was this one.
    ///
    /// # Errors
    ///
    /// When the delete fails.
    pub async fn remove_user(&self, user: i64) -> laravel::Result<()> {
        CurrentTeam::query()
            .filter(CurrentTeam::user_id.eq(user))
            .filter(CurrentTeam::team_id.eq(self.id))
            .delete()
            .await?;
        Membership::query()
            .filter(Membership::team_id.eq(self.id))
            .filter(Membership::user_id.eq(user))
            .delete()
            .await?;
        Ok(())
    }

    /// Invite `email` (once per team).
    ///
    /// # Errors
    ///
    /// When the insert fails.
    pub async fn invite(&self, email: &str) -> laravel::Result<TeamInvitation> {
        let email = email.trim().to_lowercase();
        if let Some(existing) = TeamInvitation::query()
            .filter(TeamInvitation::team_id.eq(self.id))
            .filter(TeamInvitation::email.eq(email.clone()))
            .first()
            .await?
        {
            return Ok(existing);
        }
        create!(TeamInvitation {
            team_id: self.id,
            email,
        })
        .await
    }

    /// Pending invitations.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn invitations(&self) -> laravel::Result<Vec<TeamInvitation>> {
        TeamInvitation::query()
            .filter(TeamInvitation::team_id.eq(self.id))
            .order_by(TeamInvitation::id.asc())
            .get()
            .await
    }

    /// Policy: only the owner may update the team.
    #[must_use]
    pub const fn can_update(&self, user: i64) -> bool {
        self.is_owned_by(user)
    }

    /// Policy: a personal team can't be deleted.
    #[must_use]
    pub const fn can_delete(&self) -> bool {
        !self.personal_team
    }

    /// Delete the team with its memberships, invitations and current-team rows.
    ///
    /// # Errors
    ///
    /// When a delete fails.
    pub async fn delete_cascade(self) -> laravel::Result<()> {
        let id = self.id;
        Membership::query()
            .filter(Membership::team_id.eq(id))
            .delete()
            .await?;
        TeamInvitation::query()
            .filter(TeamInvitation::team_id.eq(id))
            .delete()
            .await?;
        CurrentTeam::query()
            .filter(CurrentTeam::team_id.eq(id))
            .delete()
            .await?;
        self.delete().await?;
        Ok(())
    }
}

impl TeamInvitation {
    /// Add `user` to the team and delete the invitation.
    ///
    /// # Errors
    ///
    /// When the team is gone or a query fails.
    pub async fn accept(self, user: i64) -> laravel::Result<Team> {
        let Some(team) = Team::find(self.team_id).await? else {
            return Err(laravel::abort(404));
        };
        team.add_user(user).await?;
        self.delete().await?;
        Ok(team)
    }
}

/// Make `team` `user`'s current team. `false` (and nothing changes) when they don't belong to it.
///
/// # Errors
///
/// When a query fails.
pub async fn switch_team(user: i64, team: &Team) -> laravel::Result<bool> {
    if !team.has_user(user).await? {
        return Ok(false);
    }
    match CurrentTeam::query()
        .filter(CurrentTeam::user_id.eq(user))
        .first()
        .await?
    {
        Some(mut current) => {
            update!(current { team_id: team.id }).await?;
        }
        None => {
            create!(CurrentTeam {
                user_id: user,
                team_id: team.id,
            })
            .await?;
        }
    }
    Ok(true)
}

/// `user`'s current team. Without one, switches to their personal team (as PHP does).
///
/// # Errors
///
/// When a query fails.
pub async fn current_team(user: i64) -> laravel::Result<Option<Team>> {
    if let Some(current) = CurrentTeam::query()
        .filter(CurrentTeam::user_id.eq(user))
        .first()
        .await?
        && let Some(team) = Team::find(current.team_id).await?
    {
        return Ok(Some(team));
    }
    let Some(personal) = Team::personal_of(user).await? else {
        return Ok(None);
    };
    switch_team(user, &personal).await?;
    Ok(Some(personal))
}

/// Reads `TEAMS_*` and registers the migration.
pub struct TeamsServiceProvider;

impl ServiceProvider for TeamsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(TeamsConfig {
            personal_teams: env.get("TEAMS_PERSONAL_TEAMS").unwrap_or(true),
        });
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");
