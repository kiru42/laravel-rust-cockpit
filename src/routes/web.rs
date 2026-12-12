use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{
    asks, bookmarks, brain_view, checkins, completions, folders, goals, list_items, lists, notes, postponements,
    push_subscriptions, redemptions, review, rewards, routines, settings, today, todos, undos, week, whatsapp,
};

pub fn routes(route: &mut Router) {
    route.get("/", todos::index);
    route.get("/folders", folders::index);
    route.get("/notes", notes::show);
    route.get("/brain", brain_view::home);
    route.get("/brain/tree", brain_view::tree);
    route.get("/brain/search", brain_view::search);
    route.get("/brain/map", brain_view::map);
    route.get("/ask", asks::index);
    route.post("/ask", asks::store);
    route.post("/todos", todos::store);
    route.put("/todos", todos::update);
    route.post("/completions", completions::store);
    route.post("/postponements", postponements::store);
    route.get("/today", today::index);
    route.get("/week", week::index);
    route.get("/routines", routines::index);
    route.post("/checkins", checkins::store);
    route.get("/goals", goals::index);
    route.get("/rewards", rewards::index);
    route.post("/rewards/redemptions", redemptions::store);
    route.get("/review", review::index);
    route.get("/bookmarks", bookmarks::index);
    route.post("/bookmarks", bookmarks::store);
    route.get("/lists", lists::index);
    route.post("/lists/items", list_items::store);
    route.get("/settings", settings::index);
    route.post("/settings/language", settings::language);
    route.post("/push/subscriptions", push_subscriptions::store);
    route.delete("/push/subscriptions", push_subscriptions::destroy);
    route.post("/push/test", push_subscriptions::test);
    route.post("/undo", undos::store);
    route.get("/whatsapp", whatsapp::index);
    route.post("/whatsapp/drafts", whatsapp::store_draft);
    route.post("/whatsapp/drafts/suggestions", whatsapp::store_suggestion);
    route.post("/whatsapp/messages", whatsapp::store_message);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
