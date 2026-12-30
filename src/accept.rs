//! What version 1.1 must do, one file for each feature. `harness/features.json` lists these tests, and
//! `harness/harness.py check` runs them. They were written before the features, and whoever writes a feature must not
//! change them. Ignored until the features are done, so that the other tests stay useful meanwhile.

mod commands;
mod fillers;
mod hands_free;
mod learn;
mod rules;
mod snippets;
mod undo;
