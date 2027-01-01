//! Screens and sound of the game. Everything but `main.rs` works without a window: [`front::Front`]
//! takes the player's input 50 times a second and gives a 320x200 picture and sounds to play.
//!
//! `$` numbers are offsets in the loaded program, as in `MECHANICS.md`.

pub mod art;
pub mod audio;
pub mod canvas;
pub mod demo;
pub mod front;
pub mod level_view;
pub mod menus;
pub mod save;
pub mod scenes;
pub mod text;
