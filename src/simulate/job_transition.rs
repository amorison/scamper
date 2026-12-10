use rand::RngExt;

use crate::{
    ModelPars, N_AGE_BANDS, N_CLASSES,
    agents::agent_modules::work::{WorkStatus, lose_job},
    common::{
        income::assign_wage,
        job_market::{assign_job, calc_age_class_shares, compute_ur_by_class_age},
        social::change_status,
    },
    full_model::{Model, person::Id},
    population::PopIterOrder,
    utilities::Months,
};

#[derive(Default)]
pub struct JobCache {
    urates: [[f64; N_AGE_BANDS]; N_CLASSES],
}

pub fn job_pre_calc(model: &mut Model, order: &PopIterOrder, pars: &ModelPars) {
    let shares = calc_age_class_shares(model, order);
    let unemployment_rate = model.unemployment_series.rate(model.date);
    model.job_cache.urates = compute_ur_by_class_age(unemployment_rate, shares, pars);
}

pub fn employed_transition(p_id: Id, model: &mut Model, pars: &ModelPars) {
    let person = model.pop.alive_mut(p_id);
    if let WorkStatus::Employed { hired, .. } = &person.work.status {
        let prob_fired = {
            if model.date - *hired < Months::new(1) {
                0.0
            } else {
                let ur = model.job_cache.urates[person.class.rank_idx()][person.basic.age.band()];
                1.0 - 1.0 / (pars.work.hire_rate / (1.0 / ur - 1.0)).exp()
            }
        };

        if model.rng.random_bool(prob_fired) {
            lose_job(p_id, model);
            change_status(p_id, WorkStatus::Unemployed, model);
        } else {
            let worked_hours = person.task.todo_tally.work as f64;
            if person.work.working_hours > 0 {
                person.work.working_periods += worked_hours / person.work.working_hours as f64;
            }
            person.work.work_experience += worked_hours / pars.work.weekly_hours[0] as f64;
            assign_wage(person, &mut model.rng, pars);
        }
    }
}

fn calc_hire_probability(pars: &ModelPars) -> f64 {
    1.0 - 1.0 / pars.work.hire_rate.exp()
}

pub fn unemployed_transition(p_id: Id, model: &mut Model, pars: &ModelPars) {
    let person = model.pop.alive(p_id);
    if !person.work.is_unemployed() {
        return;
    }

    let prob_hired = calc_hire_probability(pars);

    if model.rng.random_bool(prob_hired) {
        assign_job(p_id, pars, model);
    }
}
