use crate::error::{Error, Result};
use crate::protocol::command::{inject_payload, output_payload};
use crate::protocol::opcode::MAX_BUTTONS;
use crate::protocol::{FrameType, RST_F_NVS};
use crate::types::output::check_key_light;
use crate::types::{
    Action, Class, OutputTarget, OutputValue, PadButton, PadTouch, ReleaseTarget, Usage,
};

use super::Device;

impl Device {
    /// `INJECT`: override a momentary usage of any class (button, key, media, pad button, pad finger).
    pub fn inject(&self, usage: impl Into<Usage>, action: Action) -> Result<()> {
        let u = usage.into();
        validate_inject(u)?;
        // Serialised against recovery re-sends, or a stale press can land after a release.
        let guard = self.link.state_guard();
        self.link.desired().lock().apply(u, action);
        let (class, id) = u.class_id();
        let payload = inject_payload(class, id, action.as_u8());
        match action {
            Action::SoftRelease => guard.let_go(FrameType::Inject, &payload),
            Action::Press | Action::ForceRelease => guard.set(FrameType::Inject, &payload),
        }
    }

    /// Press (force down) a button, key, media usage or pad button, or put a pad finger down where
    /// [`move_finger`](Self::move_finger) has set it.
    pub fn press(&self, usage: impl Into<Usage>) -> Result<()> {
        self.inject(usage, Action::Press)
    }

    /// Soft-release: clear the injected press or lift the injected finger, leaving a hold on the real
    /// device intact. On a motor, trigger effect or light, end an [`output`](Self::output): the device
    /// goes back to what the game set.
    pub fn release(&self, target: impl Into<ReleaseTarget>) -> Result<()> {
        match target.into() {
            ReleaseTarget::Usage(u) => self.inject(u, Action::SoftRelease),
            ReleaseTarget::Output(o) => {
                o.check()?;
                self.send_output(o, None)
            }
        }
    }

    /// Force-release: force the usage inactive, masking a hold on the real device too.
    pub fn force_release(&self, usage: impl Into<Usage>) -> Result<()> {
        self.inject(usage, Action::ForceRelease)
    }

    /// `OUTPUT`: set a motor, trigger effect or light, whatever the game or the PC writes to it, until
    /// [`release`](Self::release); reverts on control-PC silence.
    ///
    /// | Target | Value |
    /// |---|---|
    /// | [`PadMotor`](crate::PadMotor) | a level, 0 to 65535 |
    /// | [`PadTrigger`](crate::PadTrigger) | a [`TriggerEffect`](crate::TriggerEffect) |
    /// | [`PadLight::Colour`](crate::PadLight::Colour) | an [`Rgb`](crate::Rgb) |
    /// | [`PadLight::Player`](crate::PadLight::Player) | a mask, 0 to 255, one bit a light. A pad that lights one at a time shows the lowest set |
    /// | [`PadLight::Mute`](crate::PadLight::Mute) | 0 off, 1 on, 2 pulsing |
    /// | [`PadLight::Guide`](crate::PadLight::Guide) | a brightness, 0 to 255 |
    /// | [`KeyLight`](crate::KeyLight) | `true` or `false` |
    ///
    /// A value of another kind, or outside its range, gives
    /// [`Error::OutputValue`](crate::Error::OutputValue). An output the device lacks is ignored with no
    /// reply; [`Caps`](crate::Caps) says what it has.
    ///
    /// ```no_run
    /// # use medius::{Device, KeyLight, PadLight, PadMotor, PadTrigger, Result, Rgb, TriggerEffect};
    /// # fn main() -> Result<()> {
    /// let device = Device::find()?;
    /// device.output(PadMotor::Low, 30000)?;
    /// device.output(PadLight::Colour, Rgb(255, 0, 0))?;
    /// device.output(PadTrigger::Right, TriggerEffect::weapon(2, 5, 8))?;
    /// device.output(KeyLight::CapsLock, true)?;
    /// device.release(PadMotor::Low)?; // back to what the game set
    /// # Ok(()) }
    /// ```
    pub fn output(
        &self,
        target: impl Into<OutputTarget>,
        value: impl Into<OutputValue>,
    ) -> Result<()> {
        let target = target.into();
        let data = target.data(value.into())?;
        self.send_output(target, Some(&data))
    }

    fn send_output(&self, target: OutputTarget, data: Option<&[u8]>) -> Result<()> {
        let key = target.class_id();
        let payload = output_payload(key.0, key.1, data);
        // Serialised and recorded as `send_lock` does it.
        let guard = self.link.state_guard();
        let prior = self
            .link
            .desired()
            .lock()
            .apply_output(key, data.is_some().then(|| payload.clone()));
        let sent = match data {
            Some(_) => guard.set(FrameType::Output, &payload),
            None => guard.let_go(FrameType::Output, &payload),
        };
        if sent.is_err() {
            self.link.desired().lock().restore_output(key, prior);
        }
        sent
    }

    /// `RESET`: return to passthrough, clearing injection and ending any open catch stream.
    pub fn reset(&self) -> Result<()> {
        self.reset_frame(&[0])
    }

    /// `RESET` with its NVS flag: [`reset`](Self::reset), then the box erases its persistent store
    /// and reboots with defaults and its MAC-derived name. Erases the name, every option and
    /// everything learned about devices seen, descriptor patch sets included. The control port
    /// stays enumerated during the reboot, so queries time out with the link up: poll one until it
    /// replies.
    pub fn factory_reset(&self) -> Result<()> {
        self.reset_frame(&[RST_F_NVS])
    }

    // Both resets clear the same session state here; the NVS flag changes only what the box does.
    // The payload byte is always sent: the box requires a payload on every command.
    fn reset_frame(&self, payload: &[u8]) -> Result<()> {
        let _guard = self.link.state_guard();
        self.link.desired().lock().clear();
        self.link.catch_disconnect_all_locked();
        let sent = self.link.send(FrameType::Reset, payload);
        if let Err(Error::Io(_)) = sent {
            // Without the NVS flag: only a call that returns `Ok` erases the box's store.
            self.link.desired().lock().let_go(FrameType::Reset, &[0]);
        }
        sent
    }
}

// The box drops an id its class doesn't have, with no reply.
pub(crate) fn validate_usage(u: Usage) -> Result<()> {
    let named = match u.class {
        Class::PadButton => PadButton::from_u16(u.id).is_some(),
        Class::PadTouch => PadTouch::from_u16(u.id).is_some(),
        Class::KeyLight => return check_key_light(u.id),
        Class::Button | Class::Key | Class::Media => true,
    };
    if !named {
        return Err(Error::UnknownId {
            class: u.class,
            id: u.id,
        });
    }
    Ok(())
}

// The transform and clip trigger tables hold no button, key or media usage a device can't have. 0x00 is no
// key and 0x01 to 0x03 are error codes.
pub(crate) fn validate_table_usage(u: Usage) -> Result<()> {
    let real = match u.class {
        Class::Button => u.id < MAX_BUTTONS.into(),
        Class::Key => (0x04..=0xFF).contains(&u.id),
        Class::Media => u.id != 0,
        Class::PadButton | Class::PadTouch | Class::KeyLight => return validate_usage(u),
    };
    if !real {
        return Err(Error::UnknownId {
            class: u.class,
            id: u.id,
        });
    }
    Ok(())
}

// A keyboard's light is something the PC sets, so the box takes no `INJECT` for one.
pub(crate) fn validate_inject(u: Usage) -> Result<()> {
    if u.class == Class::KeyLight {
        return Err(Error::UnsupportedControl {
            what: "keyboard light",
            verb: "inject",
            instead: "output to set it and release to let it go",
        });
    }
    validate_usage(u)
}
