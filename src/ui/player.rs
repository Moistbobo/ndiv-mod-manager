//! Plays one of the mod editor's sounds at a time.

use std::num::NonZero;

use ndiv_mod_manager::equipment::ItemRef;
use ndiv_mod_manager::sound::Pcm;
use ndiv_mod_manager::text;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};

/// What a sound was started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A sound row of an item's page.
    Row { item: ItemRef, key: &'static str },
    /// A file that replaces one of the game's sounds.
    File { mod_id: String, rel: String },
}

struct Playing {
    source: Source,
    /// The sound the source named when it started.
    name: String,
    player: rodio::Player,
}

#[derive(Default)]
pub struct Player {
    /// Opened for each sound, so that a change of the default device is followed.
    now: Option<(Playing, MixerDeviceSink)>,
}

impl Player {
    pub fn play(&mut self, source: Source, name: String, pcm: Pcm) -> Result<(), String> {
        self.stop();
        let (Some(channels), Some(rate)) = (NonZero::new(pcm.channels), NonZero::new(pcm.rate))
        else {
            return Err(text::no_audio().into());
        };
        let mut device = DeviceSinkBuilder::open_default_sink().map_err(|e| {
            log::warn!("audio output: {e}");
            text::no_audio_output().to_owned()
        })?;
        device.log_on_drop(false);
        let player = rodio::Player::connect_new(device.mixer());
        player.append(SamplesBuffer::new(channels, rate, pcm.samples));
        let playing = Playing {
            source,
            name,
            player,
        };
        self.now = Some((playing, device));
        Ok(())
    }

    pub fn stop(&mut self) {
        self.now = None;
    }

    /// The row of `item` that is playing.
    pub fn playing(&self, item: &ItemRef) -> Option<&'static str> {
        match &self.now.as_ref()?.0.source {
            Source::Row { item: playing, key } if playing == item => Some(key),
            _ => None,
        }
    }

    /// The replacement file of the mod that is playing.
    pub fn playing_file(&self, mod_id: &str) -> Option<&str> {
        match &self.now.as_ref()?.0.source {
            Source::File { mod_id: id, rel } if id == mod_id => Some(rel),
            _ => None,
        }
    }

    /// Stops a sound that has ended, or that is no longer on screen. `named` gives the sound a
    /// source on screen names now. Returns whether a sound is still playing.
    pub fn update<'a>(&mut self, named: impl FnOnce(&Source) -> Option<&'a str>) -> bool {
        let Some((playing, _)) = &self.now else {
            return false;
        };
        let shown = named(&playing.source) == Some(playing.name.as_str());
        if playing.player.empty() || !shown {
            self.stop();
        }
        self.now.is_some()
    }
}
