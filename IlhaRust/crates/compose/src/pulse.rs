//! One slow clock for everything that moves forever: a record turning, the bars of the music.
//! Each of them animated on its own makes the system redraw at every refresh of the display, hundreds
//! of times a second on a fast one. Sharing this clock they all move together, 30 times a second,
//! and not at all once nobody needs it.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::*;
use windows::Foundation::TimeSpan;
use windows::UI::Composition::*;

pub const BEATS: i32 = 30;
/// Seconds until the clock starts over. What follows it has to fit a whole number of times.
pub const ROUND: i32 = 360;

#[derive(Default)]
pub struct Pulse {
    props: RefCell<Option<CompositionPropertySet>>,
    users: Rc<Cell<u32>>,
}
/// The clock runs while one of these exists.
pub struct Beat {
    props: CompositionPropertySet,
    users: Rc<Cell<u32>>,
}
impl Drop for Beat {
    fn drop(&mut self) {
        self.users.set(self.users.get() - 1);
        if self.users.get() == 0 {
            let _ = self.props.StopAnimation(h!("t")); // stays where it was
        }
    }
}
impl Pulse {
    fn props(&self, c: &Compositor) -> Result<CompositionPropertySet> {
        if let Some(p) = &*self.props.borrow() {
            return Ok(p.clone());
        }
        let p = c.CreatePropertySet()?;
        p.InsertScalar(h!("t"), 0.0)?;
        Ok(self.props.borrow_mut().insert(p).clone())
    }
    pub(crate) fn run(&self, c: &Compositor) -> Result<Beat> {
        let props = self.props(c)?;
        if self.users.get() == 0 {
            let a = c.CreateScalarKeyFrameAnimation()?;
            let steps = c.CreateStepEasingFunctionWithStepCount(ROUND * BEATS)?;
            a.InsertExpressionKeyFrame(0.0, h!("this.StartingValue"))?;
            a.InsertExpressionKeyFrameWithEasingFunction(1.0, &HSTRING::from(format!("this.StartingValue + {ROUND}")), &steps)?;
            a.SetDuration(TimeSpan { Duration: ROUND as i64 * 10_000_000 })?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            props.StartAnimation(h!("t"), &a)?;
        }
        self.users.set(self.users.get() + 1);
        Ok(Beat { props, users: self.users.clone() })
    }
    /// A value made of the seconds on the clock, `p.t`.
    pub(crate) fn expression(&self, c: &Compositor, e: &str) -> Result<ExpressionAnimation> {
        let a = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        a.SetReferenceParameter(h!("p"), &self.props(c)?)?;
        Ok(a)
    }
}
