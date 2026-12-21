use crate::db::{require_readable, require_writable, DbState, DbStatus};
use crate::import::import_promas_folder;
use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::PathBuf;
use tauri::{Manager, State};

fn map_err(e: impl ToString) -> String {
    e.to_string()
}

fn lock_read(state: &DbState) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, String> {
    require_readable(state)?;
    state.conn.lock().map_err(map_err)
}

fn lock_write(state: &DbState) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, String> {
    require_writable(state)?;
    state.conn.lock().map_err(map_err)
}

// ─── System ───────────────────────────────────────────────────────────

#[tauri::command]
pub fn get_sysdata(state: State<DbState>) -> Result<SysData, String> {
    let conn = lock_read(&state)?;
    conn.query_row(
        "SELECT company,address1,address2,city,zip,close_date,next_invoice,next_order,next_estimate,terms_days,interest_rate FROM sysdata WHERE id=1",
        [],
        |r| {
            Ok(SysData {
                company: r.get(0)?,
                address1: r.get(1)?,
                address2: r.get(2)?,
                city: r.get(3)?,
                zip: r.get(4)?,
                close_date: r.get(5)?,
                next_invoice: r.get(6)?,
                next_order: r.get(7)?,
                next_estimate: r.get(8)?,
                terms_days: r.get(9)?,
                interest_rate: r.get(10)?,
            })
        },
    )
    .map_err(map_err)
}

#[tauri::command]
pub fn save_sysdata(state: State<DbState>, data: SysData) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        r#"UPDATE sysdata SET company=?,address1=?,address2=?,city=?,zip=?,close_date=?,
           next_invoice=?,next_order=?,next_estimate=?,terms_days=?,interest_rate=? WHERE id=1"#,
        params![
            data.company,
            data.address1,
            data.address2,
            data.city,
            data.zip,
            data.close_date,
            data.next_invoice,
            data.next_order,
            data.next_estimate,
            data.terms_days,
            data.interest_rate
        ],
    )
    .map_err(map_err)?;
    Ok(())
}

fn map_invoice(r: &rusqlite::Row<'_>) -> rusqlite::Result<Invoice> {
    Ok(Invoice {
        company_no: r.get(0)?,
        pro_no: r.get(1)?,
        sales_date: r.get(2)?,
        invoice: r.get(3)?,
        order_no: r.get(4)?,
        order_date: r.get(5)?,
        order_man: r.get(6)?,
        sales_unit: r.get(7)?,
        sales_size: r.get(8)?,
        sales_total: r.get(9)?,
        sales_pay: r.get(10)?,
        sales_bal: r.get(11)?,
        pay_total: r.get(12)?,
        balance: r.get(13)?,
        sales_term: r.get(14)?,
        sales_due: r.get(15)?,
        cust_po_no: r.get(16)?,
        discount_on: r.get(17)?,
        discount: r.get(18)?,
        deposit_ref: r.get(19)?,
        remark1: r.get(20)?,
        remark2: r.get(21)?,
        status: r.get(22)?,
        voided: r.get::<_, i64>(23)? != 0,
        material_cost: r.get(24)?,
        paint_supply_co: r.get(25)?,
        company_name: r.get(26)?,
        property_name: r.get(27)?,
        property_street: r.get(28)?,
    })
}

// ─── Companies ────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_companies(state: State<DbState>, params: ListParams) -> Result<Vec<Company>, String> {
    let conn = lock_read(&state)?;
    let include_voided = params.include_voided.unwrap_or(false);
    let search = params.search.unwrap_or_default();
    let limit = params.limit.unwrap_or(500);
    let offset = params.offset.unwrap_or(0);
    let mut stmt = conn
        .prepare(
            r#"SELECT company_no,name,class,street,city,state,zip,phone,phone2,phone3,phone4,
               contact,enter_date,page_map,last_pro_id,memo,voided
               FROM companies
               WHERE (?1 OR voided=0)
                 AND (
                   promas_match(
                        COALESCE(companies.company_no,'') || ' ' || COALESCE(companies.name,'') || ' ' || COALESCE(companies.phone,'') || ' ' ||
                        COALESCE(companies.contact,'') || ' ' || COALESCE(companies.street,'') || ' ' || COALESCE(companies.city,'') || ' ' ||
                        COALESCE(companies.zip,''),
                        ?2)
                   OR EXISTS (
                     SELECT 1 FROM properties
                     WHERE properties.company_no = companies.company_no
                       AND promas_match(
                            COALESCE(properties.pro_no,'') || ' ' || COALESCE(properties.name,'') || ' ' ||
                            COALESCE(properties.street,'') || ' ' || COALESCE(properties.city,'') || ' ' ||
                            COALESCE(properties.state,'') || ' ' || COALESCE(properties.zip,'') || ' ' ||
                            COALESCE(properties.contact,'') || ' ' || COALESCE(properties.manager,''),
                            ?2)
                   )
                 )
               ORDER BY company_no
               LIMIT ?3 OFFSET ?4"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(params![include_voided, search, limit, offset], |r| {
            Ok(Company {
                company_no: r.get(0)?,
                name: r.get(1)?,
                class: r.get(2)?,
                street: r.get(3)?,
                city: r.get(4)?,
                state: r.get(5)?,
                zip: r.get(6)?,
                phone: r.get(7)?,
                phone2: r.get(8)?,
                phone3: r.get(9)?,
                phone4: r.get(10)?,
                contact: r.get(11)?,
                enter_date: r.get(12)?,
                page_map: r.get(13)?,
                last_pro_id: r.get(14)?,
                memo: r.get(15)?,
                voided: r.get::<_, i64>(16)? != 0,
            })
        })
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn get_company(state: State<DbState>, company_no: String) -> Result<Option<Company>, String> {
    let conn = lock_read(&state)?;
    conn.query_row(
        r#"SELECT company_no,name,class,street,city,state,zip,phone,phone2,phone3,phone4,
           contact,enter_date,page_map,last_pro_id,memo,voided FROM companies WHERE company_no=?"#,
        params![company_no],
        |r| {
            Ok(Company {
                company_no: r.get(0)?,
                name: r.get(1)?,
                class: r.get(2)?,
                street: r.get(3)?,
                city: r.get(4)?,
                state: r.get(5)?,
                zip: r.get(6)?,
                phone: r.get(7)?,
                phone2: r.get(8)?,
                phone3: r.get(9)?,
                phone4: r.get(10)?,
                contact: r.get(11)?,
                enter_date: r.get(12)?,
                page_map: r.get(13)?,
                last_pro_id: r.get(14)?,
                memo: r.get(15)?,
                voided: r.get::<_, i64>(16)? != 0,
            })
        },
    )
    .optional()
    .map_err(map_err)
}

fn next_company_no_conn(conn: &Connection) -> Result<String, String> {
    let max: i64 = conn
        .query_row(
            r#"SELECT COALESCE(MAX(CAST(company_no AS INTEGER)), 999)
               FROM companies
               WHERE TRIM(company_no) != '' AND company_no GLOB '[0-9]*'"#,
            [],
            |r| r.get(0),
        )
        .unwrap_or(999);
    Ok((max + 1).to_string())
}

#[tauri::command]
pub fn next_company_no(state: State<DbState>) -> Result<String, String> {
    let conn = lock_read(&state)?;
    next_company_no_conn(&conn)
}

#[tauri::command]
pub fn save_company(state: State<DbState>, mut company: Company) -> Result<String, String> {
    let conn = lock_write(&state)?;
    if company.company_no.trim().is_empty() {
        company.company_no = next_company_no_conn(&conn)?;
    }
    conn.execute(
        r#"INSERT INTO companies
           (company_no,name,class,street,city,state,zip,phone,phone2,phone3,phone4,
            contact,enter_date,page_map,last_pro_id,memo,voided)
           VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
           ON CONFLICT(company_no) DO UPDATE SET
             name=excluded.name,class=excluded.class,street=excluded.street,city=excluded.city,
             state=excluded.state,zip=excluded.zip,phone=excluded.phone,phone2=excluded.phone2,
             phone3=excluded.phone3,phone4=excluded.phone4,contact=excluded.contact,
             enter_date=excluded.enter_date,page_map=excluded.page_map,last_pro_id=excluded.last_pro_id,
             memo=excluded.memo,voided=excluded.voided"#,
        params![
            company.company_no,
            company.name,
            company.class,
            company.street,
            company.city,
            company.state,
            company.zip,
            company.phone,
            company.phone2,
            company.phone3,
            company.phone4,
            company.contact,
            company.enter_date,
            company.page_map,
            company.last_pro_id,
            company.memo,
            if company.voided { 1 } else { 0 },
        ],
    )
    .map_err(map_err)?;
    Ok(company.company_no)
}

#[tauri::command]
pub fn delete_company(state: State<DbState>, company_no: String) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        "UPDATE companies SET voided=1 WHERE company_no=?",
        params![company_no],
    )
    .map_err(map_err)?;
    Ok(())
}

// ─── Properties ───────────────────────────────────────────────────────

#[tauri::command]
pub fn list_properties(state: State<DbState>, params: ListParams) -> Result<Vec<Property>, String> {
    let conn = lock_read(&state)?;
    let include_voided = params.include_voided.unwrap_or(false);
    let search = params.search.unwrap_or_default();
    let company_no = params.company_no.unwrap_or_default();
    let limit = params.limit.unwrap_or(500);
    let offset = params.offset.unwrap_or(0);
    let mut stmt = conn
        .prepare(
            r#"SELECT company_no,pro_no,name,class,street,city,state,zip,phone,phone2,
               contact,no_of_unit,manager,page_map,key_info,paint_time,comment1,comment2,memo,voided
               FROM properties
               WHERE (?1 OR voided=0)
                 AND (?2='' OR company_no=?2)
                 AND promas_match(
                      COALESCE(pro_no,'') || ' ' || COALESCE(name,'') || ' ' || COALESCE(phone,'') || ' ' ||
                      COALESCE(phone2,'') || ' ' || COALESCE(street,'') || ' ' || COALESCE(city,'') || ' ' ||
                      COALESCE(state,'') || ' ' || COALESCE(zip,'') || ' ' || COALESCE(contact,'') || ' ' ||
                      COALESCE(manager,''),
                      ?3)
               ORDER BY company_no, pro_no
               LIMIT ?4 OFFSET ?5"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(
            params![include_voided, company_no, search, limit, offset],
            |r| {
                Ok(Property {
                    company_no: r.get(0)?,
                    pro_no: r.get(1)?,
                    name: r.get(2)?,
                    class: r.get(3)?,
                    street: r.get(4)?,
                    city: r.get(5)?,
                    state: r.get(6)?,
                    zip: r.get(7)?,
                    phone: r.get(8)?,
                    phone2: r.get(9)?,
                    contact: r.get(10)?,
                    no_of_unit: r.get(11)?,
                    manager: r.get(12)?,
                    page_map: r.get(13)?,
                    key_info: r.get(14)?,
                    paint_time: r.get(15)?,
                    comment1: r.get(16)?,
                    comment2: r.get(17)?,
                    memo: r.get(18)?,
                    voided: r.get::<_, i64>(19)? != 0,
                })
            },
        )
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn save_property(state: State<DbState>, property: Property) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        r#"INSERT INTO properties
           (company_no,pro_no,name,class,street,city,state,zip,phone,phone2,
            contact,no_of_unit,manager,page_map,key_info,paint_time,comment1,comment2,memo,voided)
           VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
           ON CONFLICT(company_no,pro_no) DO UPDATE SET
             name=excluded.name,class=excluded.class,street=excluded.street,city=excluded.city,
             state=excluded.state,zip=excluded.zip,phone=excluded.phone,phone2=excluded.phone2,
             contact=excluded.contact,no_of_unit=excluded.no_of_unit,manager=excluded.manager,
             page_map=excluded.page_map,key_info=excluded.key_info,paint_time=excluded.paint_time,
             comment1=excluded.comment1,comment2=excluded.comment2,memo=excluded.memo,voided=excluded.voided"#,
        params![
            property.company_no,
            property.pro_no,
            property.name,
            property.class,
            property.street,
            property.city,
            property.state,
            property.zip,
            property.phone,
            property.phone2,
            property.contact,
            property.no_of_unit,
            property.manager,
            property.page_map,
            property.key_info,
            property.paint_time,
            property.comment1,
            property.comment2,
            property.memo,
            if property.voided { 1 } else { 0 },
        ],
    )
    .map_err(map_err)?;
    Ok(())
}

// ─── Employees ────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_employees(state: State<DbState>, params: ListParams) -> Result<Vec<Employee>, String> {
    let conn = lock_read(&state)?;
    let include_voided = params.include_voided.unwrap_or(false);
    let search = params.search.unwrap_or_default();
    let mut stmt = conn
        .prepare(
            r#"SELECT emp_no,name,class,street,city,state,zip,phone,contact,enter_date,
               commission,ssno,birth_date,voided FROM employees
               WHERE (?1 OR voided=0)
                 AND promas_match(
                      COALESCE(emp_no,'') || ' ' || COALESCE(name,'') || ' ' || COALESCE(phone,''),
                      ?2)
               ORDER BY emp_no"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(params![include_voided, search], |r| {
            Ok(Employee {
                emp_no: r.get(0)?,
                name: r.get(1)?,
                class: r.get(2)?,
                street: r.get(3)?,
                city: r.get(4)?,
                state: r.get(5)?,
                zip: r.get(6)?,
                phone: r.get(7)?,
                contact: r.get(8)?,
                enter_date: r.get(9)?,
                commission: r.get(10)?,
                ssno: r.get(11)?,
                birth_date: r.get(12)?,
                voided: r.get::<_, i64>(13)? != 0,
            })
        })
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn save_employee(state: State<DbState>, employee: Employee) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        r#"INSERT INTO employees
           (emp_no,name,class,street,city,state,zip,phone,contact,enter_date,commission,ssno,birth_date,voided)
           VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)
           ON CONFLICT(emp_no) DO UPDATE SET
             name=excluded.name,class=excluded.class,street=excluded.street,city=excluded.city,
             state=excluded.state,zip=excluded.zip,phone=excluded.phone,contact=excluded.contact,
             enter_date=excluded.enter_date,commission=excluded.commission,ssno=excluded.ssno,
             birth_date=excluded.birth_date,voided=excluded.voided"#,
        params![
            employee.emp_no,
            employee.name,
            employee.class,
            employee.street,
            employee.city,
            employee.state,
            employee.zip,
            employee.phone,
            employee.contact,
            employee.enter_date,
            employee.commission,
            employee.ssno,
            employee.birth_date,
            if employee.voided { 1 } else { 0 },
        ],
    )
    .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_employee(state: State<DbState>, emp_no: String) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        "UPDATE employees SET voided=1 WHERE emp_no=?",
        params![emp_no],
    )
    .map_err(map_err)?;
    Ok(())
}

// ─── Work persons (invoice Work Person dropdown) ──────────────────────
// Deleting or renaming a catalog row does not update invoice_lines.
// Past invoices keep the emp_no text they were saved with.

pub fn list_work_person_records(conn: &Connection) -> Result<Vec<WorkPerson>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT name, COALESCE(worker_no, ''), COALESCE(address, ''), COALESCE(phone, ''), COALESCE(active, 1) FROM work_persons ORDER BY name COLLATE NOCASE",
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map([], |r| {
            let active: i64 = r.get(4)?;
            Ok(WorkPerson {
                name: r.get(0)?,
                worker_no: r.get(1)?,
                address: r.get(2)?,
                phone: r.get(3)?,
                active: active != 0,
                original_name: String::new(),
            })
        })
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

pub fn write_work_person(conn: &Connection, person: &WorkPerson) -> Result<(), String> {
    let name = person.name.trim();
    if name.is_empty() {
        return Err("Work person name required".into());
    }
    let worker_no = person.worker_no.trim();
    let address = person.address.trim();
    let phone = person.phone.trim();
    let active: i64 = if person.active { 1 } else { 0 };
    let original = person.original_name.trim();
    let key = if original.is_empty() { name } else { original };
    let stored_id: Option<String> = if original.is_empty() {
        None
    } else {
        conn.query_row(
            "SELECT TRIM(COALESCE(worker_no, '')) FROM work_persons WHERE name = ?1 COLLATE NOCASE",
            params![key],
            |r| r.get(0),
        )
        .ok()
    };
    // A new person, or one whose ID is being cleared, still needs an ID.
    // A legacy row that was saved with a blank ID can change Active only.
    if worker_no.is_empty() {
        let keeping_blank = stored_id.as_deref().is_some_and(|existing| existing.is_empty());
        if !keeping_blank {
            return Err("ID number is required".into());
        }
    }

    if !original.is_empty() && !original.eq_ignore_ascii_case(name) {
        let clash: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM work_persons WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |r| r.get(0),
            )
            .map_err(map_err)?;
        if clash > 0 {
            return Err("A worker with that name already exists".into());
        }
    }

    // An ID number is required. A filled-in ID belongs to one person.
    // Someone who already has this ID in the database may keep it: a catalog
    // that was duplicated before the rule existed can still be edited and saved.
    if !worker_no.is_empty() {
        let current: Option<String> = conn
            .query_row(
                "SELECT TRIM(COALESCE(worker_no, '')) FROM work_persons WHERE name = ?1 COLLATE NOCASE",
                params![key],
                |r| r.get(0),
            )
            .ok();
        let keeping = current
            .as_deref()
            .is_some_and(|existing| existing.eq_ignore_ascii_case(worker_no));
        if !keeping {
            let id_clash: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM work_persons
                     WHERE TRIM(worker_no) = ?1 COLLATE NOCASE
                       AND name != ?2 COLLATE NOCASE",
                    params![worker_no, key],
                    |r| r.get(0),
                )
                .map_err(map_err)?;
            if id_clash > 0 {
                return Err("Worker ID must be unique".into());
            }
        }
    }

    let updated = conn
        .execute(
            "UPDATE work_persons SET name = ?1, worker_no = ?2, address = ?3, phone = ?4, active = ?5 WHERE name = ?6 COLLATE NOCASE",
            params![name, worker_no, address, phone, active, key],
        )
        .map_err(map_err)?;
    if updated == 0 {
        conn.execute(
            "INSERT INTO work_persons (name, worker_no, address, phone, active) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name, worker_no, address, phone, active],
        )
        .map_err(map_err)?;
    }
    Ok(())
}

pub fn remove_work_person(conn: &Connection, name: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM work_persons WHERE name = ?1 COLLATE NOCASE",
        params![name.trim()],
    )
    .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn list_work_persons(state: State<DbState>) -> Result<Vec<WorkPerson>, String> {
    let conn = lock_read(&state)?;
    list_work_person_records(&conn)
}

#[tauri::command]
pub fn save_work_person(
    state: State<DbState>,
    person: WorkPerson,
) -> Result<Vec<WorkPerson>, String> {
    let conn = lock_write(&state)?;
    write_work_person(&conn, &person)?;
    list_work_person_records(&conn)
}

#[tauri::command]
pub fn delete_work_person(state: State<DbState>, name: String) -> Result<Vec<WorkPerson>, String> {
    let conn = lock_write(&state)?;
    remove_work_person(&conn, &name)?;
    list_work_person_records(&conn)
}

// ─── Job descriptions (invoice and work-order description list) ───────
// Deleting or renaming a catalog row does not rewrite invoice lines.

fn parse_extra_prices(raw: Option<String>) -> std::collections::BTreeMap<String, f64> {
    let Some(raw) = raw.filter(|text| !text.trim().is_empty()) else {
        return std::collections::BTreeMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn job_from_row(r: &rusqlite::Row) -> rusqlite::Result<JobDescription> {
    Ok(JobDescription {
        description: r.get(0)?,
        original_description: String::new(),
        single: r.get(1)?,
        one_plus_one: r.get(2)?,
        two_plus_one: r.get(3)?,
        two_plus_two: r.get(4)?,
        three_plus_two: r.get(5)?,
        four_plus_two: r.get(6)?,
        occupied: r.get(7)?,
        fixed: r.get(8)?,
        extra_prices: parse_extra_prices(r.get(9)?),
    })
}

pub fn list_job_description_records(conn: &Connection) -> Result<Vec<JobDescription>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT description, price_single, price_11, price_21, price_22, price_32, price_42, price_occupied, fixed_price, size_prices
             FROM job_descriptions ORDER BY sort_order, description COLLATE NOCASE",
        )
        .map_err(map_err)?;
    let rows = stmt.query_map([], job_from_row).map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

pub fn write_job_description(conn: &Connection, job: &JobDescription) -> Result<(), String> {
    let description = job.description.trim();
    if description.is_empty() {
        return Err("Job description required".into());
    }
    let original = job.original_description.trim();
    let key = if original.is_empty() {
        description
    } else {
        original
    };
    if !original.is_empty() && !original.eq_ignore_ascii_case(description) {
        let clash: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM job_descriptions WHERE description = ?1 COLLATE NOCASE",
                params![description],
                |r| r.get(0),
            )
            .map_err(map_err)?;
        if clash > 0 {
            return Err("A job description with that name already exists".into());
        }
    }
    let extra = serde_json::to_string(&job.extra_prices).unwrap_or_else(|_| "{}".to_string());
    let updated = conn
        .execute(
            "UPDATE job_descriptions
             SET description = ?1,
                 price_single = ?2, price_11 = ?3, price_21 = ?4,
                 price_22 = ?5, price_32 = ?6, price_42 = ?7, price_occupied = ?8, fixed_price = ?9,
                 size_prices = ?10
             WHERE description = ?11 COLLATE NOCASE",
            params![
                description,
                job.single,
                job.one_plus_one,
                job.two_plus_one,
                job.two_plus_two,
                job.three_plus_two,
                job.four_plus_two,
                job.occupied,
                job.fixed,
                extra,
                key,
            ],
        )
        .map_err(map_err)?;
    if updated == 0 {
        let next: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM job_descriptions",
                [],
                |r| r.get(0),
            )
            .map_err(map_err)?;
        conn.execute(
            "INSERT INTO job_descriptions (
                description, sort_order,
                price_single, price_11, price_21, price_22, price_32, price_42, price_occupied, fixed_price,
                size_prices
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                description,
                next,
                job.single,
                job.one_plus_one,
                job.two_plus_one,
                job.two_plus_two,
                job.three_plus_two,
                job.four_plus_two,
                job.occupied,
                job.fixed,
                extra,
            ],
        )
        .map_err(map_err)?;
    }
    Ok(())
}

pub fn remove_job_description(conn: &Connection, description: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM job_descriptions WHERE description = ?1 COLLATE NOCASE",
        params![description.trim()],
    )
    .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn list_job_descriptions(state: State<DbState>) -> Result<Vec<JobDescription>, String> {
    let conn = lock_read(&state)?;
    list_job_description_records(&conn)
}

#[tauri::command]
pub fn save_job_description(
    state: State<DbState>,
    job: JobDescription,
) -> Result<Vec<JobDescription>, String> {
    let conn = lock_write(&state)?;
    write_job_description(&conn, &job)?;
    list_job_description_records(&conn)
}

#[tauri::command]
pub fn delete_job_description(
    state: State<DbState>,
    description: String,
) -> Result<Vec<JobDescription>, String> {
    let conn = lock_write(&state)?;
    remove_job_description(&conn, &description)?;
    list_job_description_records(&conn)
}

// ─── Paint supply companies (invoice header list) ─────────────────────

fn list_paint_supply_names(conn: &rusqlite::Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            r#"SELECT TRIM(name) FROM paint_supply_cos
               WHERE TRIM(name) != ''
               ORDER BY sort_order, name COLLATE NOCASE"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn list_paint_supply_cos(state: State<DbState>) -> Result<Vec<String>, String> {
    let conn = lock_read(&state)?;
    list_paint_supply_names(&conn)
}

#[tauri::command]
pub fn save_paint_supply_co(state: State<DbState>, name: String) -> Result<Vec<String>, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Paint supply company required".into());
    }
    let conn = lock_write(&state)?;
    let next: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM paint_supply_cos",
            [],
            |r| r.get(0),
        )
        .map_err(map_err)?;
    conn.execute(
        "INSERT OR IGNORE INTO paint_supply_cos (name, sort_order) VALUES (?1, ?2)",
        params![name, next],
    )
    .map_err(map_err)?;
    list_paint_supply_names(&conn)
}

#[tauri::command]
pub fn delete_paint_supply_co(state: State<DbState>, name: String) -> Result<Vec<String>, String> {
    let conn = lock_write(&state)?;
    remove_paint_supply_co(&conn, &name)?;
    list_paint_supply_names(&conn)
}

pub fn remove_paint_supply_co(conn: &Connection, name: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM paint_supply_cos WHERE name = ?1 COLLATE NOCASE",
        params![name.trim()],
    )
    .map_err(map_err)?;
    Ok(())
}

fn list_catalog_names(conn: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT TRIM(name) FROM {table} WHERE TRIM(name) != '' ORDER BY sort_order, name COLLATE NOCASE"
        ))
        .map_err(map_err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

fn write_catalog_name(conn: &Connection, table: &str, name: &str, empty_message: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(empty_message.into());
    }
    let next: i64 = conn
        .query_row(
            &format!("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM {table}"),
            [],
            |r| r.get(0),
        )
        .map_err(map_err)?;
    conn.execute(
        &format!("INSERT OR IGNORE INTO {table} (name, sort_order) VALUES (?1, ?2)"),
        params![name, next],
    )
    .map_err(map_err)?;
    Ok(())
}

fn remove_catalog_name(conn: &Connection, table: &str, name: &str) -> Result<(), String> {
    conn.execute(
        &format!("DELETE FROM {table} WHERE name = ?1 COLLATE NOCASE"),
        params![name.trim()],
    )
    .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn list_unit_sizes(state: State<DbState>) -> Result<Vec<String>, String> {
    let conn = lock_read(&state)?;
    list_catalog_names(&conn, "unit_sizes")
}

#[tauri::command]
pub fn save_unit_size(state: State<DbState>, name: String) -> Result<Vec<String>, String> {
    let conn = lock_write(&state)?;
    write_catalog_name(&conn, "unit_sizes", &name, "Unit size required")?;
    list_catalog_names(&conn, "unit_sizes")
}

#[tauri::command]
pub fn delete_unit_size(state: State<DbState>, name: String) -> Result<Vec<String>, String> {
    let conn = lock_write(&state)?;
    remove_catalog_name(&conn, "unit_sizes", &name)?;
    list_catalog_names(&conn, "unit_sizes")
}

// ─── Work Types ───────────────────────────────────────────────────────

#[tauri::command]
pub fn list_work_types(state: State<DbState>, params: ListParams) -> Result<Vec<WorkType>, String> {
    let conn = lock_read(&state)?;
    let include_voided = params.include_voided.unwrap_or(false);
    let search = params.search.unwrap_or_default();
    let mut stmt = conn
        .prepare(
            r#"SELECT code_no,work_type,description,price,voided FROM work_types
               WHERE (?1 OR voided=0)
                 AND promas_match(COALESCE(code_no,'') || ' ' || COALESCE(description,''), ?2)
               ORDER BY code_no"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(params![include_voided, search], |r| {
            Ok(WorkType {
                code_no: r.get(0)?,
                work_type: r.get(1)?,
                description: r.get(2)?,
                price: r.get(3)?,
                voided: r.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn save_work_type(state: State<DbState>, work_type: WorkType) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        r#"INSERT INTO work_types (code_no,work_type,description,price,voided)
           VALUES (?,?,?,?,?)
           ON CONFLICT(code_no) DO UPDATE SET
             work_type=excluded.work_type,description=excluded.description,
             price=excluded.price,voided=excluded.voided"#,
        params![
            work_type.code_no,
            work_type.work_type,
            work_type.description,
            work_type.price,
            if work_type.voided { 1 } else { 0 },
        ],
    )
    .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_work_type(state: State<DbState>, code_no: String) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        "UPDATE work_types SET voided=1 WHERE code_no=?",
        params![code_no],
    )
    .map_err(map_err)?;
    Ok(())
}

// ─── Invoices ─────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_invoices(state: State<DbState>, params: ListParams) -> Result<Vec<Invoice>, String> {
    let conn = lock_read(&state)?;
    let include_voided = params.include_voided.unwrap_or(false);
    let search = params.search.unwrap_or_default();
    let company_no = params.company_no.unwrap_or_default();
    let pro_no = params.pro_no.unwrap_or_default();
    let from_date = params.from_date.unwrap_or_default();
    let to_date = params.to_date.unwrap_or_default();
    let limit = params.limit.unwrap_or(200);
    let offset = params.offset.unwrap_or(0);

    let mut stmt = conn
        .prepare(
            r#"SELECT i.company_no,i.pro_no,i.sales_date,i.invoice,i.order_no,i.order_date,i.order_man,
               i.sales_unit,i.sales_size,i.sales_total,i.sales_pay,i.sales_bal,i.pay_total,i.balance,
               i.sales_term,i.sales_due,i.cust_po_no,i.discount_on,i.discount,i.deposit_ref,
               i.remark1,i.remark2,i.status,i.voided,i.material_cost,i.paint_supply_co,c.name,p.name,p.street
               FROM invoices i
               LEFT JOIN companies c ON c.company_no=i.company_no
               LEFT JOIN properties p ON p.company_no=i.company_no AND p.pro_no=i.pro_no
               WHERE (?1 OR i.voided=0)
                 AND (?2='' OR i.company_no=?2)
                 AND (?3='' OR i.pro_no=?3)
                 AND (?4='' OR i.sales_date>=?4)
                 AND (?5='' OR i.sales_date<=?5)
                 AND promas_match(
                      CAST(i.invoice AS TEXT) || ' ' || COALESCE(i.sales_unit,'') || ' ' ||
                      COALESCE(c.name,'') || ' ' || COALESCE(c.contact,'') || ' ' || COALESCE(i.cust_po_no,'') || ' ' ||
                      COALESCE(p.street,'') || ' ' || COALESCE(p.city,'') || ' ' || COALESCE(p.zip,'') || ' ' ||
                      COALESCE(p.name,'') || ' ' || COALESCE(p.contact,'') || ' ' || COALESCE(p.manager,''),
                      ?6)
               ORDER BY i.sales_date DESC, i.invoice DESC
               LIMIT ?7 OFFSET ?8"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(
            params![
                include_voided,
                company_no,
                pro_no,
                from_date,
                to_date,
                search,
                limit,
                offset
            ],
            map_invoice,
        )
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn get_invoice(
    state: State<DbState>,
    company_no: String,
    pro_no: String,
    sales_date: String,
    invoice: i64,
) -> Result<Option<InvoiceWithLines>, String> {
    let conn = lock_read(&state)?;
    let inv = conn
        .query_row(
            r#"SELECT i.company_no,i.pro_no,i.sales_date,i.invoice,i.order_no,i.order_date,i.order_man,
               i.sales_unit,i.sales_size,i.sales_total,i.sales_pay,i.sales_bal,i.pay_total,i.balance,
               i.sales_term,i.sales_due,i.cust_po_no,i.discount_on,i.discount,i.deposit_ref,
               i.remark1,i.remark2,i.status,i.voided,i.material_cost,i.paint_supply_co,c.name,p.name,p.street
               FROM invoices i
               LEFT JOIN companies c ON c.company_no=i.company_no
               LEFT JOIN properties p ON p.company_no=i.company_no AND p.pro_no=i.pro_no
               WHERE i.company_no=? AND i.pro_no=? AND i.sales_date=? AND i.invoice=?"#,
            params![company_no, pro_no, sales_date, invoice],
            map_invoice,
        )
        .optional()
        .map_err(map_err)?;

    let Some(invoice_row) = inv else {
        return Ok(None);
    };

    let mut stmt = conn
        .prepare(
            r#"SELECT id,company_no,pro_no,sales_date,invoice,line_no,code_no,description,
               work_date,work_type,price,emp_no,emp_price,commission,status
               FROM invoice_lines
               WHERE company_no=? AND pro_no=? AND sales_date=? AND invoice=?
               ORDER BY line_no"#,
        )
        .map_err(map_err)?;
    let lines = stmt
        .query_map(
            params![
                invoice_row.company_no,
                invoice_row.pro_no,
                invoice_row.sales_date,
                invoice_row.invoice
            ],
            |r| {
                Ok(InvoiceLine {
                    id: r.get(0)?,
                    company_no: r.get(1)?,
                    pro_no: r.get(2)?,
                    sales_date: r.get(3)?,
                    invoice: r.get(4)?,
                    line_no: r.get(5)?,
                    code_no: r.get(6)?,
                    description: r.get(7)?,
                    work_date: r.get(8)?,
                    work_type: r.get(9)?,
                    price: r.get(10)?,
                    emp_no: r.get(11)?,
                    emp_price: r.get(12)?,
                    commission: r.get(13)?,
                    status: r.get(14)?,
                })
            },
        )
        .map_err(map_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_err)?;

    Ok(Some(InvoiceWithLines {
        invoice: invoice_row,
        lines,
    }))
}

#[tauri::command]
pub fn save_invoice(state: State<DbState>, data: InvoiceWithLines) -> Result<i64, String> {
    let mut conn = lock_write(&state)?;
    crate::ops::save_invoice(&mut conn, data)
}

#[tauri::command]
pub fn void_invoice(
    state: State<DbState>,
    company_no: String,
    pro_no: String,
    sales_date: String,
    invoice: i64,
) -> Result<(), String> {
    let conn = lock_write(&state)?;
    crate::ops::void_invoice(&conn, &company_no, &pro_no, &sales_date, invoice)
}

// ─── Cash Receipts ────────────────────────────────────────────────────

#[tauri::command]
pub fn list_cash_receipts(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<CashReceipt>, String> {
    let conn = lock_read(&state)?;
    crate::ops::list_cash_receipts(&conn, &params)
}

#[tauri::command]
pub fn save_cash_receipt(state: State<DbState>, receipt: CashReceipt) -> Result<(), String> {
    let mut conn = lock_write(&state)?;
    crate::ops::save_cash_receipt(&mut conn, receipt)
}

#[tauri::command]
pub fn delete_cash_receipt(state: State<DbState>, id: i64) -> Result<(), String> {
    let mut conn = lock_write(&state)?;
    crate::ops::delete_cash_receipt(&mut conn, id)
}

// ─── Work Orders ──────────────────────────────────────────────────────

#[tauri::command]
pub fn list_work_orders(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<WorkOrder>, String> {
    let conn = lock_read(&state)?;
    let include_voided = params.include_voided.unwrap_or(false);
    let search = params.search.unwrap_or_default();
    let company_no = params.company_no.unwrap_or_default();
    let limit = params.limit.unwrap_or(200);

    let mut stmt = conn
        .prepare(
            r#"SELECT w.company_no,w.pro_no,w.order_date,w.order_no,w.work_date,w.order_unit,w.order_size,
               w.order_man,w.order_by,w.cust_po_no,w.remark1,w.remark2,w.status,w.voided,c.name,p.name
               FROM work_orders w
               LEFT JOIN companies c ON c.company_no=w.company_no
               LEFT JOIN properties p ON p.company_no=w.company_no AND p.pro_no=w.pro_no
               WHERE (?1 OR w.voided=0)
                 AND (?2='' OR w.company_no=?2)
                 AND promas_match(
                      CAST(w.order_no AS TEXT) || ' ' || COALESCE(w.order_unit,'') || ' ' ||
                      COALESCE(c.name,'') || ' ' || COALESCE(c.contact,'') || ' ' ||
                      COALESCE(p.street,'') || ' ' || COALESCE(p.city,'') || ' ' || COALESCE(p.zip,'') || ' ' ||
                      COALESCE(p.name,'') || ' ' || COALESCE(p.contact,'') || ' ' || COALESCE(p.manager,''),
                      ?3)
               ORDER BY w.order_date DESC, w.order_no DESC
               LIMIT ?4"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(
            params![include_voided, company_no, search, limit],
            |r| {
                Ok(WorkOrder {
                    company_no: r.get(0)?,
                    pro_no: r.get(1)?,
                    order_date: r.get(2)?,
                    order_no: r.get(3)?,
                    work_date: r.get(4)?,
                    order_unit: r.get(5)?,
                    order_size: r.get(6)?,
                    order_man: r.get(7)?,
                    order_by: r.get(8)?,
                    cust_po_no: r.get(9)?,
                    remark1: r.get(10)?,
                    remark2: r.get(11)?,
                    status: r.get(12)?,
                    voided: r.get::<_, i64>(13)? != 0,
                    company_name: r.get(14)?,
                    property_name: r.get(15)?,
                })
            },
        )
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn save_work_order(state: State<DbState>, data: WorkOrderWithLines) -> Result<i64, String> {
    let mut conn = lock_write(&state)?;
    crate::ops::save_work_order(&mut conn, data)
}

#[tauri::command]
pub fn get_work_order(
    state: State<DbState>,
    company_no: String,
    pro_no: String,
    order_date: String,
    order_no: i64,
) -> Result<Option<WorkOrderWithLines>, String> {
    let conn = lock_read(&state)?;
    crate::ops::get_work_order(&conn, &company_no, &pro_no, &order_date, order_no)
}

#[tauri::command]
pub fn void_work_order(
    state: State<DbState>,
    company_no: String,
    pro_no: String,
    order_date: String,
    order_no: i64,
) -> Result<(), String> {
    let conn = lock_write(&state)?;
    crate::ops::void_work_order(&conn, &company_no, &pro_no, &order_date, order_no)
}

// ─── Materials ────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_materials(state: State<DbState>, params: ListParams) -> Result<Vec<Material>, String> {
    let conn = lock_read(&state)?;
    crate::ops::list_materials(&conn, &params)
}

#[tauri::command]
pub fn save_material(state: State<DbState>, material: Material) -> Result<(), String> {
    let conn = lock_write(&state)?;
    if let Some(id) = material.id {
        conn.execute(
            r#"UPDATE materials SET emp_no=?,description=?,mat_date=?,amount=?,status=?,voided=? WHERE id=?"#,
            params![
                material.emp_no,
                material.description,
                material.mat_date,
                material.amount,
                material.status,
                if material.voided { 1 } else { 0 },
                id
            ],
        )
        .map_err(map_err)?;
    } else {
        conn.execute(
            r#"INSERT INTO materials (emp_no,description,mat_date,amount,status,voided)
               VALUES (?,?,?,?,?,?)"#,
            params![
                material.emp_no,
                material.description,
                material.mat_date,
                material.amount,
                material.status,
                if material.voided { 1 } else { 0 },
            ],
        )
        .map_err(map_err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn delete_material(state: State<DbState>, id: i64) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute("UPDATE materials SET voided=1 WHERE id=?", params![id])
        .map_err(map_err)?;
    Ok(())
}

// ─── Reports ──────────────────────────────────────────────────────────

#[tauri::command]
pub fn report_aging(
    state: State<DbState>,
    as_of: Option<String>,
    search: Option<String>,
) -> Result<Vec<AgingRow>, String> {
    let conn = lock_read(&state)?;
    crate::ops::report_aging(&conn, as_of, search)
}

#[tauri::command]
pub fn report_sales_analysis(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<SalesAnalysisRow>, String> {
    let conn = lock_read(&state)?;
    crate::ops::report_sales_analysis(&conn, &params)
}

#[tauri::command]
pub fn report_payroll(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<PayrollRow>, String> {
    let conn = lock_read(&state)?;
    crate::ops::report_payroll(&conn, &params)
}

#[tauri::command]
pub fn report_paint_usage(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<PaintUsageRow>, String> {
    let conn = lock_read(&state)?;
    crate::ops::report_paint_usage(&conn, &params)
}

#[tauri::command]
pub fn report_worker_wages(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<WorkerWageRow>, String> {
    let conn = lock_read(&state)?;
    crate::ops::report_worker_wages(&conn, &params)
}

// ─── Import ───────────────────────────────────────────────────────────

#[tauri::command]
pub fn import_dbf_folder(state: State<DbState>, folder: String) -> Result<ImportResult, String> {
    log::info!(target: "promas::db", "import_dbf_folder {folder}");
    let mut conn = lock_write(&state)?;
    let path = PathBuf::from(&folder);
    let promas = crate::import::resolve_promas_data_dir(&path)?;
    log::info!(
        target: "promas::db",
        "import_dbf_folder resolved {} → {}",
        path.display(),
        promas.display()
    );
    let result = import_promas_folder(&mut conn, &promas)?;
    log::info!(
        target: "promas::db",
        "import_dbf_folder done companies={} invoices={}",
        result.companies,
        result.invoices
    );
    Ok(result)
}

#[tauri::command]
pub fn get_db_path(app: tauri::AppHandle) -> Result<String, String> {
    let path = crate::db::resolve_db_path(&app)?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn get_db_status(state: State<DbState>) -> Result<DbStatus, String> {
    state.snapshot_status()
}

/// Try read/write again (and pending migrations). Falls back to view-only or
/// unreadable without restarting the app.
#[tauri::command]
pub fn retry_db_open(app: tauri::AppHandle, state: State<DbState>) -> Result<DbStatus, String> {
    let path = crate::db::resolve_db_path(&app)?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    log::info!(target: "promas::db", "retry_db_open {}", path.display());
    crate::db::reopen_into(&state, &path)
}

fn vacuum_into(state: &State<DbState>, dest_path: &str) -> Result<(), String> {
    let dest = PathBuf::from(dest_path);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create backup dir: {e}"))?;
    }
    if dest.exists() {
        std::fs::remove_file(&dest).map_err(|e| format!("remove existing file: {e}"))?;
    }
    let conn = lock_read(state)?;
    conn.execute("VACUUM INTO ?1", [dest.display().to_string()])
        .map_err(|e| format!("backup database: {e}"))?;
    Ok(())
}

/// Backup the live database to `dest_path`.
#[tauri::command]
pub fn backup_database(state: State<DbState>, dest_path: String) -> Result<(), String> {
    log::info!(target: "promas::db", "backup_database → {dest_path}");
    let result = vacuum_into(&state, &dest_path);
    if let Err(ref e) = result {
        log::error!(target: "promas::db", "backup_database failed: {e}");
    }
    result
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetDbLocationResult {
    pub path: String,
    /// false when an existing file was opened (never overwritten).
    pub created: bool,
}

/// Point the app at a database file path.
/// - If the file exists: open it as-is (never overwrite / copy into it).
/// - If it does not exist: create a new empty database there.
/// The path is persisted for future startups.
#[tauri::command]
pub fn set_db_location(
    app: tauri::AppHandle,
    state: State<DbState>,
    path: String,
) -> Result<SetDbLocationResult, String> {
    let new_path = crate::db::normalize_db_file_path(&path)?;
    crate::db::ensure_db_parent(&new_path)?;

    let current = crate::db::resolve_db_path(&app)?;
    let existed = new_path.exists();

    // Never write/copy into an existing file. `open_and_migrate` only opens +
    // applies CREATE IF NOT EXISTS schema; it does not replace file contents.
    if current != new_path || !existed {
        crate::db::with_db_closed(&state, &new_path, &current, || Ok(()))?;
    } else {
        crate::db::reopen_into(&state, &new_path)?;
    }

    crate::db::save_db_location(&app, &new_path)?;
    log::info!(
        target: "promas::db",
        "set_db_location → {} ({})",
        new_path.display(),
        if existed {
            "opened existing — not overwritten"
        } else {
            "created new empty database"
        }
    );

    Ok(SetDbLocationResult {
        path: new_path.display().to_string(),
        created: !existed,
    })
}

/// Replace the live database with a user-selected SQLite file.
#[tauri::command]
pub fn import_database(
    app: tauri::AppHandle,
    state: State<DbState>,
    source_path: String,
) -> Result<String, String> {
    log::info!(target: "promas::db", "import_database from {source_path}");
    require_writable(&state)?;
    let source = PathBuf::from(&source_path);
    let current = crate::db::resolve_db_path(&app)?;

    crate::db::with_db_closed(&state, &current, &current, || {
        crate::db::import_replace_database(&current, &source)
    })?;

    Ok(current.display().to_string())
}

// ─── Estimates ─────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_estimates(state: State<DbState>, params: ListParams) -> Result<Vec<Estimate>, String> {
    let conn = lock_read(&state)?;
    let company_no = params.company_no.unwrap_or_default();
    let include_voided = params.include_voided.unwrap_or(false);
    let mut stmt = conn
        .prepare(
            r#"SELECT id,company_no,est_date,est_no,form_no,memo,status,voided
               FROM estimates
               WHERE (?1 OR voided=0)
                 AND (?2='' OR company_no=?2)
               ORDER BY est_date DESC, est_no DESC"#,
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map(params![include_voided, company_no], |r| {
            Ok(Estimate {
                id: r.get(0)?,
                company_no: r.get(1)?,
                est_date: r.get(2)?,
                est_no: r.get(3)?,
                form_no: r.get(4)?,
                memo: r.get(5)?,
                status: r.get(6)?,
                voided: r.get::<_, i64>(7)? != 0,
            })
        })
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn save_estimate(state: State<DbState>, estimate: Estimate) -> Result<i64, String> {
    let mut conn = lock_write(&state)?;
    crate::ops::save_estimate(&mut conn, estimate)
}

#[tauri::command]
pub fn void_estimate(state: State<DbState>, id: i64) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        "UPDATE estimates SET voided=1, status='V' WHERE id=?",
        params![id],
    )
    .map_err(map_err)?;
    Ok(())
}

// ─── Forms ─────────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_forms(state: State<DbState>) -> Result<Vec<FormRecord>, String> {
    let conn = lock_read(&state)?;
    let mut stmt = conn
        .prepare("SELECT form_no, content FROM forms ORDER BY form_no")
        .map_err(map_err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(FormRecord {
                form_no: r.get(0)?,
                content: r.get(1)?,
            })
        })
        .map_err(map_err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_err)
}

#[tauri::command]
pub fn save_form(state: State<DbState>, form: FormRecord) -> Result<(), String> {
    let conn = lock_write(&state)?;
    conn.execute(
        r#"INSERT INTO forms (form_no, content) VALUES (?,?)
           ON CONFLICT(form_no) DO UPDATE SET content=excluded.content"#,
        params![form.form_no, form.content],
    )
    .map_err(map_err)?;
    Ok(())
}

// ─── Reindex (Misc #2) ─────────────────────────────────────────────────

#[tauri::command]
pub fn reindex_data_files(state: State<DbState>) -> Result<String, String> {
    let conn = lock_write(&state)?;
    // SQLite equivalent of Clipper REINDEX on all .NTX files
    conn.execute_batch(
        r#"
        REINDEX;
        ANALYZE;
        "#,
    )
    .map_err(map_err)?;
    Ok("Reindexing Data Files...... done.".into())
}

// ─── Check Missing Invoice ─────────────────────────────────────────────

#[tauri::command]
pub fn report_missing_invoices(
    state: State<DbState>,
    params: ListParams,
) -> Result<Vec<MissingInvoiceRow>, String> {
    let conn = lock_read(&state)?;
    crate::ops::report_missing_invoices(&conn, &params)
}

// ─── Observability ─────────────────────────────────────────────────────

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendDiagnostics {
    pub db_path: String,
    pub log_dir: String,
    pub rust_version: String,
    pub crate_version: String,
    /// Compile-time target triple (e.g. x86_64-pc-windows-msvc).
    pub target_triple: String,
}

#[tauri::command]
pub fn get_backend_diagnostics(app: tauri::AppHandle) -> Result<BackendDiagnostics, String> {
    let db_path = crate::db::resolve_db_path(&app)?;
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    if !log_dir.exists() {
        let _ = std::fs::create_dir_all(&log_dir);
    }
    let triple = env!("PROMAS_TARGET").to_string();
    log::info!(
        target: "promas::diag",
        "diagnostics snapshot db={} log_dir={} target={}",
        db_path.display(),
        log_dir.display(),
        triple
    );
    Ok(BackendDiagnostics {
        db_path: db_path.display().to_string(),
        log_dir: log_dir.display().to_string(),
        rust_version: env!("PROMAS_RUSTC_VERSION").to_string(),
        crate_version: env!("CARGO_PKG_VERSION").to_string(),
        target_triple: triple,
    })
}

#[tauri::command]
pub fn open_log_dir(app: tauri::AppHandle) -> Result<(), String> {
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&log_dir).map_err(|e| format!("create log dir: {e}"))?;
    log::info!(target: "promas::diag", "open log dir {}", log_dir.display());
    tauri_plugin_opener::open_path(&log_dir, None::<&str>).map_err(|e| format!("open log dir: {e}"))
}

/// What the save dialog shows: its title, the suggested file name, and the file type filter.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDialog {
    pub title: String,
    pub file_name: String,
    pub filter_name: String,
    pub extensions: Vec<String>,
}

/// Asks where to save, then writes `contents` there as UTF-8 (diagnostics and
/// Excel exports). Returns the chosen path, or None if the user cancels.
/// The dialog opens here, not in the page, so the page can't choose the path.
#[tauri::command]
pub async fn save_text_file(
    window: tauri::Window,
    dialog: SaveDialog,
    contents: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let extensions: Vec<&str> = dialog.extensions.iter().map(String::as_str).collect();
    let mut picker = window
        .dialog()
        .file()
        .set_title(dialog.title)
        .set_file_name(dialog.file_name)
        .add_filter(dialog.filter_name, &extensions);
    #[cfg(desktop)]
    {
        picker = picker.set_parent(&window);
    }
    let Some(chosen) = picker.blocking_save_file() else {
        return Ok(None);
    };
    let path = chosen.simplified().into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, contents.as_bytes())
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    log::info!(target: "promas::diag", "saved text file → {}", path.display());
    Ok(Some(path.display().to_string()))
}

/// User confirmed quit — tear down the window and exit the process.
#[tauri::command]
pub fn confirm_quit(app: tauri::AppHandle) -> Result<(), String> {
    crate::ALLOW_CLOSE.store(true, std::sync::atomic::Ordering::SeqCst);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.destroy();
    }
    app.exit(0);
    Ok(())
}
