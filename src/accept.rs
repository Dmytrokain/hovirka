//! What the app must do, one file for each feature. `harness/features.json` lists these tests, and
//! `harness/harness.py check` runs them. They were written before the features, and whoever writes a feature must not
//! change them.

mod ask;
mod cloud;
mod commands;
mod corner;
mod crash;
mod demo;
mod desk;
mod features;
mod fillers;
mod hands_free;
mod hear;
mod hotkeys;
mod icon;
mod learn;
mod look;
mod marks;
mod meter;
mod mix;
mod named;
mod presence;
mod recent;
mod rewritten;
mod rows;
#[cfg(not(target_os = "macos"))] // the Mac has its own windows
mod room;
mod rules;
mod screen;
mod search;
mod secret;
mod service;
mod signs;
mod slang;
mod snippets;
mod sounds;
mod styles;
mod summary;
mod talks;
mod tidy;
mod tour;
mod tr;
mod undo;
