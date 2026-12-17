//! Plays one of the mod editor's sounds at a time.

use std::num::NonZero;

use ndiv_mod_manager::equipment::ItemRef;
use ndiv_mod_manager::sound::Pcm;
use ndiv_mod_manager::text;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};

struct Playing {
    item: ItemRef,
    key: &'static str,
    /// The sound the row named when it started.
    name: String,
    player: rodio::Player,
}

#[derive(Default)]
pub struct Player {
    /// Opened for each sound, so that a change of the default device is followed.
    now: Option<(Playing, MixerDeviceSink)>,
}

impl Player {
    pub fn play(
        &mut self,
        item: ItemRef,
        key: &'static str,
        name: String,
        pcm: Pcm,
    ) -> Result<(), String> {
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
            item,
            key,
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
        let (playing, _) = self.now.as_ref()?;
        (playing.item == *item).then_some(playing.key)
    }

    /// Stops a sound that has ended, or whose row no longer shows it. `named` gives the item on
    /// screen and the sound its row names. Returns whether a sound is still playing.
    pub fn update<'a>(
        &mut self,
        named: impl FnOnce(&str) -> Option<(&'a ItemRef, &'a str)>,
    ) -> bool {
        let Some((playing, _)) = &self.now else {
            return false;
        };
        let shown = named(playing.key) == Some((&playing.item, playing.name.as_str()));
        if playing.player.empty() || !shown {
            self.stop();
        }
        self.now.is_some()
    }
}
