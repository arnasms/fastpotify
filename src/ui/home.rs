//! The Home page.

use std::collections::{HashMap, HashSet};

use egui::{CornerRadius, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::{PlayableItem, Playlist, join_names, pick_image};
use crate::app::App;
use crate::model::{Action, DISCOVER_TERMS, Loadable, Page, RowContext};
use crate::theme::{self, Icon};

use super::widgets::{self, TrackRow};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(6.0);
    theme::text(ui, crate::util::greeting(), theme::bold(30.0), palette.text);
    ui.add_space(12.0);
    quick_access(app, ui);
    ui.add_space(16.0);

    // What this listener reaches for comes first: the shortcuts, then the
    // things they were last inside, then the artists they play most. Spotify's
    // own editorial shelves keep the rest of the page.
    jump_back_in(app, ui);
    top_artists(app, ui);
    made_for_you(app, ui);
    recently_played(app, ui);
    top_tracks(app, ui);
    recommendations(app, ui);
}

struct Tile {
    image: Option<String>,
    name: String,
    page: Page,
    uri: Option<String>,
    liked: bool,
}

fn quick_access(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let mut tiles: Vec<Tile> = vec![Tile {
        image: None,
        name: "Liked Songs".to_string(),
        page: Page::LikedSongs,
        uri: app
            .user
            .as_ref()
            .map(|user| format!("spotify:user:{}:collection", user.id)),
        liked: true,
    }];
    if let Some(playlists) = app.library.playlists.get() {
        // Pinned playlists first, in the order they were pinned, then
        // whatever was played most recently; the library's own order only
        // decides between playlists nothing else separates.
        let pinned = |uri: &String| {
            app.settings
                .pinned_contexts
                .iter()
                .position(|held| held == uri)
        };
        let played = |uri: &String| app.recent_contexts.iter().position(|held| held == uri);
        let mut ordered: Vec<(usize, &Playlist)> = playlists.iter().enumerate().collect();
        ordered.sort_by_key(|(index, playlist)| match pinned(&playlist.uri) {
            Some(rank) => (0, rank, *index),
            None => (1, played(&playlist.uri).unwrap_or(usize::MAX), *index),
        });
        for (_, playlist) in ordered.into_iter().take(7) {
            tiles.push(Tile {
                image: pick_image(&playlist.images, 64).map(str::to_string),
                name: playlist.name.clone(),
                page: Page::Playlist(playlist.id.clone()),
                uri: Some(playlist.uri.clone()),
                liked: false,
            });
        }
    }
    let available = ui.available_width();
    let columns = ((available / 300.0).floor() as usize).clamp(2, 4);
    let gap = 10.0;
    let tile_width = (available - gap * (columns as f32 - 1.0)) / columns as f32;
    let rows = tiles.len().div_ceil(columns);
    for row in 0..rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for column in 0..columns {
                let Some(Tile {
                    image,
                    name,
                    page,
                    uri,
                    liked,
                }) = tiles.get(row * columns + column)
                else {
                    break;
                };
                let (rect, response) =
                    ui.allocate_exact_size(vec2(tile_width, 60.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let hovered = ui.rect_contains_pointer(rect);
                    let fill = if hovered {
                        palette.surface_hover
                    } else {
                        palette.surface
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                    let cover = Rect::from_min_size(rect.min, Vec2::splat(60.0));
                    if *liked {
                        super::sidebar::liked_cover(ui, cover, 6.0);
                    } else {
                        widgets::paint_cover(
                            ui,
                            &palette,
                            image.as_deref(),
                            cover,
                            6.0,
                            Icon::Music,
                        );
                    }
                    let play_room = if hovered && uri.is_some() { 52.0 } else { 12.0 };
                    let text_rect = Rect::from_min_max(
                        pos2(cover.right() + 12.0, rect.top()),
                        pos2(rect.right() - play_room, rect.bottom()),
                    );
                    ui.painter().with_clip_rect(text_rect).text(
                        pos2(text_rect.left(), rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        name,
                        theme::bold(14.5),
                        palette.text,
                    );
                    if hovered && let Some(uri) = uri {
                        let button = Rect::from_center_size(
                            pos2(rect.right() - 28.0, rect.center().y),
                            Vec2::splat(40.0),
                        );
                        let mut child =
                            ui.new_child(egui::UiBuilder::new().max_rect(button).layout(
                                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                            ));
                        if theme::circle_button(
                            &mut child,
                            Icon::PlayFilled,
                            40.0,
                            palette.accent,
                            palette.accent_hover,
                            palette.on_accent,
                            "Play",
                        )
                        .clicked()
                        {
                            app.actions.push(Action::PlayContext {
                                uri: uri.clone(),
                                offset_uri: None,
                                offset_index: None,
                            });
                        }
                    }
                }
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    app.actions.push(Action::Open(page.clone()));
                }
            }
        });
    }
}

/// One thing worth returning to: enough to draw a card and open the page.
#[derive(Clone)]
struct Recent {
    image: Option<String>,
    name: String,
    subtitle: String,
    uri: String,
    page: Page,
    round: bool,
}

/// The `wanted` context URIs the app already knows enough about to draw,
/// without asking Spotify for anything it has not fetched anyway. Home is
/// laid out every frame, so only the handful actually asked for is built;
/// the rest of the library is walked but never cloned.
fn known_contexts(app: &App, wanted: &HashSet<&str>) -> HashMap<String, Recent> {
    let mut known = HashMap::new();
    if let Some(playlists) = app.library.playlists.get() {
        for playlist in playlists {
            if !wanted.contains(playlist.uri.as_str()) {
                continue;
            }
            known.insert(
                playlist.uri.clone(),
                Recent {
                    image: pick_image(&playlist.images, 300).map(str::to_string),
                    name: playlist.name.clone(),
                    subtitle: format!("Playlist • {}", playlist.owner_name()),
                    uri: playlist.uri.clone(),
                    page: Page::Playlist(playlist.id.clone()),
                    round: false,
                },
            );
        }
    }
    for saved in &app.library.albums.items {
        let album = &saved.album;
        if !wanted.contains(album.uri.as_str()) {
            continue;
        }
        known.insert(
            album.uri.clone(),
            Recent {
                image: pick_image(&album.images, 300).map(str::to_string),
                name: album.name.clone(),
                subtitle: format!(
                    "Album • {}",
                    join_names(album.artists.iter().map(|artist| artist.name.as_str()))
                ),
                uri: album.uri.clone(),
                page: Page::Album(album.id.clone()),
                round: false,
            },
        );
    }
    for artist in &app.library.artists.items {
        if !wanted.contains(artist.uri.as_str()) {
            continue;
        }
        known.insert(
            artist.uri.clone(),
            Recent {
                image: pick_image(&artist.images, 300).map(str::to_string),
                name: artist.name.clone(),
                subtitle: "Artist".to_string(),
                uri: artist.uri.clone(),
                page: Page::Artist(artist.id.clone()),
                round: true,
            },
        );
    }
    for saved in &app.library.shows.items {
        let show = &saved.show;
        if !wanted.contains(show.uri.as_str()) {
            continue;
        }
        known.insert(
            show.uri.clone(),
            Recent {
                image: pick_image(&show.images, 300).map(str::to_string),
                name: show.name.clone(),
                subtitle: format!("Podcast • {}", show.publisher),
                uri: show.uri.clone(),
                page: Page::Show(show.id.clone()),
                round: false,
            },
        );
    }
    // An album played from a track rather than saved to the library is not in
    // any of those lists, but its cover came down with the play history.
    if let Some(history) = app.home.recently_played.get() {
        for entry in history {
            let Some(album) = &entry.track.album else {
                continue;
            };
            if album.id.is_empty() || !wanted.contains(album.uri.as_str()) {
                continue;
            }
            known.entry(album.uri.clone()).or_insert_with(|| Recent {
                image: pick_image(&album.images, 300).map(str::to_string),
                name: album.name.clone(),
                subtitle: format!("Album • {}", entry.track.artist_names()),
                uri: album.uri.clone(),
                page: Page::Album(album.id.clone()),
                round: false,
            });
        }
    }
    known
}

/// The contexts most recently played, newest first. Pinned playlists are left
/// out: they are already the first thing on the page, and every row of the
/// sidebar. Anything the app cannot resolve is skipped rather than guessed at.
fn recent_entries(app: &App, limit: usize) -> Vec<Recent> {
    let asked: Vec<&String> = app
        .recent_contexts
        .iter()
        .filter(|uri| !app.settings.pinned_contexts.contains(uri))
        .collect();
    if asked.is_empty() {
        return Vec::new();
    }
    let wanted: HashSet<&str> = asked.iter().map(|uri| uri.as_str()).collect();
    let known = known_contexts(app, &wanted);
    asked
        .into_iter()
        .filter_map(|uri| known.get(uri).cloned())
        .take(limit)
        .collect()
}

fn jump_back_in(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let recents = recent_entries(app, 12);
    if recents.is_empty() {
        return;
    }
    widgets::shelf(ui, &palette, "jump-back-in", "Jump back in", |ui| {
        for entry in &recents {
            let card = widgets::card(
                ui,
                app,
                entry.image.as_deref(),
                &entry.name,
                &entry.subtitle,
                entry.round,
                true,
            );
            if card.play {
                app.actions.push(Action::PlayContext {
                    uri: entry.uri.clone(),
                    offset_uri: None,
                    offset_index: None,
                });
            }
            if card.clicked {
                app.actions.push(Action::Open(entry.page.clone()));
            }
        }
    });
}

fn made_for_you(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let mut playlists: Vec<Playlist> = Vec::new();
    let mut loading = false;
    for term in DISCOVER_TERMS {
        match app.home.discover.get(*term) {
            Some(Loadable::Loaded(list)) => {
                for playlist in list {
                    let duplicate = playlists.iter().any(|existing| {
                        existing.id == playlist.id
                            || existing.name.eq_ignore_ascii_case(&playlist.name)
                    });
                    if !duplicate {
                        playlists.push(playlist.clone());
                    }
                }
            }
            Some(Loadable::Loading) => loading = true,
            _ => {}
        }
    }
    if playlists.is_empty() && !loading {
        return;
    }
    widgets::shelf(ui, &palette, "made-for-you", "Made for you", |ui| {
        if playlists.is_empty() {
            widgets::loading_row(ui, &palette);
        }
        for playlist in &playlists {
            let subtitle = playlist
                .description
                .as_deref()
                .map(crate::util::strip_html)
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| format!("By {}", playlist.owner_name()));
            let card = widgets::card(
                ui,
                app,
                pick_image(&playlist.images, 300),
                &playlist.name,
                &subtitle,
                false,
                true,
            );
            if card.play {
                app.actions.push(Action::PlayContext {
                    uri: playlist.uri.clone(),
                    offset_uri: None,
                    offset_index: None,
                });
            }
            if card.clicked {
                app.actions
                    .push(Action::Open(Page::Playlist(playlist.id.clone())));
            }
        }
    });
}

fn recently_played(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let history = match &app.home.recently_played {
        Loadable::Loaded(history) => history.clone(),
        Loadable::Loading | Loadable::NotLoaded => {
            widgets::shelf(ui, &palette, "recent", "Recently played", |ui| {
                widgets::loading_row(ui, &palette)
            });
            return;
        }
        Loadable::Failed(_) => return,
    };
    let mut seen = std::collections::HashSet::new();
    let tracks: Vec<_> = history
        .into_iter()
        .filter(|entry| {
            entry
                .track
                .id
                .as_ref()
                .is_some_and(|id| seen.insert(id.clone()))
        })
        .take(16)
        .collect();
    if tracks.is_empty() {
        return;
    }
    widgets::shelf(ui, &palette, "recent", "Recently played", |ui| {
        for entry in &tracks {
            let track = &entry.track;
            let card = widgets::card(
                ui,
                app,
                track.image(300),
                &track.name,
                &track.artist_names(),
                false,
                true,
            );
            if card.play {
                app.actions.push(Action::PlayUris {
                    uris: vec![track.uri.clone()],
                    index: 0,
                });
            }
            if card.clicked
                && let Some(album) = &track.album
                && !album.id.is_empty()
            {
                app.actions
                    .push(Action::Open(Page::Album(album.id.clone())));
            }
        }
    });
}

fn top_artists(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let artists = match &app.home.top_artists {
        Loadable::Loaded(artists) => artists.clone(),
        Loadable::Loading | Loadable::NotLoaded => {
            widgets::shelf(ui, &palette, "top-artists", "Your top artists", |ui| {
                widgets::loading_row(ui, &palette)
            });
            return;
        }
        Loadable::Failed(_) => return,
    };
    if artists.is_empty() {
        return;
    }
    widgets::shelf(ui, &palette, "top-artists", "Your top artists", |ui| {
        for artist in &artists {
            let card = widgets::card(
                ui,
                app,
                pick_image(&artist.images, 300),
                &artist.name,
                "Artist",
                true,
                true,
            );
            if card.play {
                app.actions.push(Action::PlayContext {
                    uri: artist.uri.clone(),
                    offset_uri: None,
                    offset_index: None,
                });
            }
            if card.clicked {
                app.actions
                    .push(Action::Open(Page::Artist(artist.id.clone())));
            }
        }
    });
}

fn track_list(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    tracks: Loadable<Vec<crate::api::models::Track>>,
    limit: usize,
    title_page: Option<Page>,
    more_label: Option<&str>,
) {
    let palette = app.palette;
    let tracks = match tracks {
        Loadable::Loaded(tracks) => tracks,
        Loadable::Loading | Loadable::NotLoaded => {
            if let Some(page) = title_page {
                if theme::link(ui, title, theme::bold(17.0), palette.text).clicked() {
                    app.actions.push(Action::Open(page));
                }
            } else {
                theme::section_title(ui, &palette, title);
            }
            widgets::loading_row(ui, &palette);
            ui.add_space(12.0);
            return;
        }
        Loadable::Failed(_) => return,
    };
    if tracks.is_empty() {
        return;
    }
    if let Some(page) = title_page {
        if theme::link(ui, title, theme::bold(17.0), palette.text).clicked() {
            app.actions.push(Action::Open(page));
        }
    } else {
        theme::section_title(ui, &palette, title);
    }
    ui.add_space(4.0);
    let uris: Vec<String> = tracks.iter().map(|track| track.uri.clone()).collect();
    let context = RowContext::Uris(uris);
    let items: Vec<PlayableItem> = tracks.into_iter().map(PlayableItem::Track).collect();
    for (index, item) in items.iter().take(limit).enumerate() {
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item,
                context: &context,
                show_cover: true,
                show_album: true,
                added_at: None,
                added_by: None,
                show_added_by: false,
                compact: false,
            },
        );
    }
    if let Some(label) = more_label
        && items.len() > limit
        && theme::link(ui, label, theme::semibold(14.0), palette.secondary).clicked()
    {
        app.actions.push(Action::Open(Page::TopSongs));
    }
    ui.add_space(16.0);
}

fn top_tracks(app: &mut App, ui: &mut egui::Ui) {
    let tracks = app.home.top_tracks.clone();
    track_list(
        app,
        ui,
        "Your top songs",
        tracks,
        10,
        Some(Page::TopSongs),
        Some("Show more top songs"),
    );
}

fn recommendations(app: &mut App, ui: &mut egui::Ui) {
    let tracks = app.home.recommendations.clone();
    track_list(app, ui, "Recommended for you", tracks, 20, None, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shelf is built out of what the app already knows: it keeps the
    /// order things were played in, skips whatever it cannot resolve, and
    /// leaves out playlists that are pinned to the top of the page anyway.
    #[test]
    fn jump_back_in_resolves_what_it_can() {
        let waker = crate::backend::Waker::default();
        let mut app = crate::demo::test_app(&waker);
        crate::demo::populate(&mut app);

        let entries = recent_entries(&app, 12);
        let uris: Vec<&str> = entries.iter().map(|entry| entry.uri.as_str()).collect();
        assert_eq!(
            uris,
            [
                "spotify:playlist:pl3",
                "spotify:album:alb1",
                "spotify:artist:art2",
                "spotify:show:sh1",
            ]
        );

        // Every kind resolves to the page it should open, and an artist is
        // the only one drawn as a circle.
        assert_eq!(entries[0].page, Page::Playlist("pl3".into()));
        assert_eq!(entries[1].page, Page::Album("alb1".into()));
        assert_eq!(entries[2].page, Page::Artist("art2".into()));
        assert_eq!(entries[3].page, Page::Show("sh1".into()));
        assert!(entries[2].round);
        assert!(!entries[0].round);
        assert!(entries.iter().all(|entry| !entry.name.is_empty()));

        crate::demo::discard(app);
    }

    #[test]
    fn jump_back_in_is_empty_with_nothing_played() {
        let waker = crate::backend::Waker::default();
        let mut app = crate::demo::test_app(&waker);
        crate::demo::populate(&mut app);
        app.recent_contexts.clear();
        assert!(recent_entries(&app, 12).is_empty());
        crate::demo::discard(app);
    }

    /// The limit is applied after the pinned and unresolvable ones are gone,
    /// so a short shelf is never padded with holes.
    #[test]
    fn jump_back_in_honours_the_limit() {
        let waker = crate::backend::Waker::default();
        let mut app = crate::demo::test_app(&waker);
        crate::demo::populate(&mut app);
        assert_eq!(recent_entries(&app, 2).len(), 2);
        crate::demo::discard(app);
    }
}
