use std::mem;

use identity_hash::IntMap;

use crate::{
    ModelPars,
    agents::tasks::{IdTask, Task},
    full_model::{
        Model,
        person::{Id, Person},
    },
    per_time::{Hourly, Weekly},
    utilities::{Date, HourInWeek},
};

pub enum WorkStatus {
    Child,
    Teenager,
    Student,
    /// Active and employed.
    Employed {
        wage: Hourly,
        tasks: Vec<(IdTask, HourInWeek)>,
        hired: Date,
    },
    /// Active without a job.
    Unemployed,
    /// Inactive, i.e. not looking for a job.
    Inactive,
    /// In maternity leave.
    Maternity {
        since: Date,
        from_status: Box<WorkStatus>,
    },
    Retired {
        pension: Weekly,
    },
}

impl WorkStatus {
    pub fn is_worker(&self) -> bool {
        match self {
            WorkStatus::Child => false,
            WorkStatus::Teenager => false,
            WorkStatus::Student => false,
            WorkStatus::Employed { .. } => true,
            WorkStatus::Unemployed => false,
            WorkStatus::Inactive => false,
            WorkStatus::Maternity { from_status, .. } => from_status.is_worker(),
            WorkStatus::Retired { .. } => false,
        }
    }

    pub fn is_active(&self) -> bool {
        match self {
            WorkStatus::Child => false,
            WorkStatus::Teenager => false,
            WorkStatus::Student => false,
            WorkStatus::Employed { .. } => true,
            WorkStatus::Unemployed => true,
            WorkStatus::Inactive => false,
            WorkStatus::Maternity { from_status, .. } => from_status.is_active(),
            WorkStatus::Retired { .. } => false,
        }
    }

    /// Care supply for this status.
    pub fn care_supply(&self, pars: &ModelPars) -> u32 {
        match self {
            WorkStatus::Child => 0,
            WorkStatus::Teenager => 10,
            WorkStatus::Student => 24,
            WorkStatus::Employed { .. } => 32,
            WorkStatus::Unemployed => 48,
            WorkStatus::Inactive => 60,
            WorkStatus::Maternity { .. } => pars.task_care.care_supply_maternity,
            WorkStatus::Retired { .. } => 60,
        }
    }

    pub fn start_maternity(&mut self, date: Date) {
        let mut old_status = WorkStatus::Child;
        mem::swap(self, &mut old_status);
        *self = WorkStatus::Maternity {
            since: date,
            from_status: Box::new(old_status),
        }
    }

    pub fn step(&mut self, date: Date, pars: &ModelPars) {
        // FIXME: move age-related status changes here
        let new_status = match self {
            WorkStatus::Maternity { since, from_status } => {
                if date - *since >= pars.work.maternity_leave_duration {
                    let mut status = WorkStatus::Child;
                    mem::swap(&mut status, from_status);
                    Some(status)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(mut new_status) = new_status {
            mem::swap(self, &mut new_status);
        }
    }
}

pub struct Work {
    /// Work status.
    pub status: WorkStatus,
    pub initial_wage: Hourly,
    pub final_wage: Hourly,
    /// Income dependent on wage/work schedule.
    pub income: Weekly,
    pub cumulative_income: f64,
    pub disposable_income: Weekly,
    /// Last income, used for pension
    pub last_income: Weekly,
    pub wealth: f64,
    pub financial_wealth: f64,
    /// Potential working hours per week
    pub working_hours: u32,
    /// Lifetime work.
    pub working_periods: f64,
    pub work_experience: f64,
}

impl Work {
    pub fn is_student(&self) -> bool {
        matches!(self.status, WorkStatus::Student)
    }

    pub fn is_worker(&self) -> bool {
        self.status.is_worker()
    }

    pub fn is_unemployed(&self) -> bool {
        matches!(self.status, WorkStatus::Unemployed)
    }

    /// Agent is susceptible to be hired/fired.
    pub fn on_job_market(&self) -> bool {
        // Agents on maternity leave are excluded from the job market.
        matches!(
            self.status,
            WorkStatus::Employed { .. } | WorkStatus::Unemployed
        )
    }

    /// Wage earned through employment, zero for people who do not work.
    pub fn wage(&self) -> Hourly {
        if let WorkStatus::Employed { wage, .. } = &self.status {
            *wage
        } else {
            Hourly::zero()
        }
    }
}

impl Default for Work {
    fn default() -> Self {
        Self {
            status: WorkStatus::Child,
            initial_wage: Hourly::zero(),
            final_wage: Hourly::zero(),
            income: Weekly::zero(),
            cumulative_income: 0.0,
            disposable_income: Weekly::zero(),
            last_income: Weekly::zero(),
            wealth: 0.0,
            financial_wealth: 0.0,
            working_hours: 0,
            working_periods: 0.0,
            work_experience: 0.0,
        }
    }
}

pub fn rm_job_tasks(person: &mut Person, task_pool: &mut IntMap<IdTask, Task>) {
    if let WorkStatus::Employed { tasks, .. } = &mut person.work.status {
        for (t_id, _) in tasks.drain(..) {
            let task = task_pool.remove(&t_id).unwrap();
            person.task.unschedule_task_if_present(&task);
        }
    }
}

pub fn lose_job(p_id: Id, model: &mut Model) {
    let person = model.pop.alive_mut(p_id);
    person.work.income = Weekly::zero();
    person.work.working_hours = 0;
    rm_job_tasks(person, &mut model.tasks);
}
