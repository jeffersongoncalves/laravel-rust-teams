![Laravel Rust Teams](banners/laravel-rust-teams.png)

# Laravel Rust Teams

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-teams?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-teams/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-teams/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-teams/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-teams?style=flat-square)](LICENSE.md)

Teams for [Laravel for Rust](https://laravel.com/rust): personal teams, memberships, email invitations, a current team per user, and the owner/personal-team policy rules. Everything lives in the package's own tables.

Rust port of [jeffersongoncalves/laravel-teams](https://github.com/jeffersongoncalves/laravel-teams).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-teams = { git = "https://github.com/jeffersongoncalves/laravel-rust-teams" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_teams::TeamsServiceProvider);
    })
```

The provider registers the migration (`teams`, `membership`, `team_invitations`, `team_current`). Run `migrate`.

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `TEAMS_PERSONAL_TEAMS` | `true` | `false` makes `Team::create_personal` a no-op |

## Usage

Users are referred to by their `i64` id, so any user model works. The PHP package created the personal team in a `User` model hook; here you call it right after creating the user:

```rust
use laravel_rust_teams::{Team, current_team, switch_team};

let user = create!(User { name: "Taylor Otwell".into(), /* ... */ }).await?;
Team::create_personal(user.id, &user.name).await?;          // "Taylor's Team"

let acme = Team::create_owned(user.id, "Acme").await?;
acme.add_user(other.id).await?;
acme.has_user(other.id).await?;                              // owner or member
acme.members().await?;                                       // member ids
acme.all_users().await?;                                     // members + owner
acme.remove_user(other.id).await?;                           // also clears their current team

let invitation = acme.invite("ada@example.com").await?;      // once per team, lower-cased
invitation.accept(ada.id).await?;                            // joins, deletes the invitation

switch_team(user.id, &acme).await?;                          // false when they don't belong
current_team(user.id).await?;                                // falls back to the personal team
Team::all_of(user.id).await?;                                // owned + member
Team::personal_of(user.id).await?;

acme.can_update(user.id);                                    // owner only
acme.can_delete();                                           // never a personal team
acme.delete_cascade().await?;                                // with memberships, invitations, current rows
```

`Team`, `Membership`, `TeamInvitation` and `CurrentTeam` are regular models, so `Team::query()` and friends work for anything else.

Differences from the PHP package: the current team is stored in `team_current` instead of a `users.current_team_id` column (the package doesn't depend on when the app creates `users`), table names are fixed, and the email check `hasUserWithEmail` is left to the app (it owns the users table).

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
