use super::{Action, ActionContext};

pub struct JointAction {
    action1: Box<dyn Action>,
    action2: Box<dyn Action>,
}

impl JointAction {
    pub fn new(action1: impl Action + 'static, action2: impl Action + 'static) -> Self {
        Self { action1: Box::new(action1), action2: Box::new(action2) }
    }
}

impl Action for JointAction {
    fn execute(&self, ctx: &mut ActionContext) {
        self.action1.execute(ctx);
        self.action2.execute(ctx);
    }
}
