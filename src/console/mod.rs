mod git_ssh;
mod inspire;
mod make_admin;
mod pipelines;
mod seed_sample;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
