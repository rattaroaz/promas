import { presetJobDescriptions, type JobDescription } from "../../src/lib/jobCatalog";
import { PAINT_SUPPLY_COMPANIES, UNIT_SIZES } from "../../src/lib/catalogSeeds";
import { recordMatchesQuery } from "../../src/lib/tokenSearch";

type E2EWorkPerson = {
  name: string;
  workerNo: string;
  address?: string;
  phone?: string;
  active: boolean;
};

/** Seeded the way a migrated catalog is: Jose's numeric employees.emp_no is 400. */
function seedWorkPersons(): E2EWorkPerson[] {
  const rows: E2EWorkPerson[] = [
    { name: "Jose Ramirez", workerNo: "400", active: true },
  ];
  // A page can start from a catalog that already shares an ID. The app has to
  // warn and still save those rows. Tests opt in before the document loads.
  try {
    if (sessionStorage.getItem("e2e-duplicate-workers") === "1") {
      rows.push({
        name: "Ana Cruz",
        workerNo: "400",
        address: "9 Pine Ave",
        phone: "555-0199",
        active: true,
      });
    }
  } catch {
    /* sessionStorage is missing when this module is read outside a document. */
  }
  return rows;
}

let workPersons: E2EWorkPerson[] = seedWorkPersons();

let jobDescriptions: JobDescription[] = presetJobDescriptions();
let unitSizes: string[] = [...UNIT_SIZES];
let paintSupplyCos: string[] = [...PAINT_SUPPLY_COMPANIES];

function listWorkPersons(): E2EWorkPerson[] {
  return [...workPersons].sort((a, b) =>
    a.name.localeCompare(b.name, undefined, { sensitivity: "base" })
  );
}

const fixtureCompany = {
  companyNo: "1000",
  name: "ACME",
  class: "A",
  street: "",
  city: "",
  state: "CA",
  zip: "",
  phone: "",
  phone2: "",
  phone3: "",
  phone4: "(818) 555-0199",
  contact: "ELAINE",
  attn: "",
  fax: "(818) 555-0199",
  pageMap: "",
  lastProId: 0,
  memo: "elaine@acme.example",
  remark1: "",
  remark2: "",
  enterDate: null,
  voided: false,
};

const fixtureCompany2 = {
  ...fixtureCompany,
  companyNo: "2000",
  name: "BAYSIDE",
  class: "B",
};

const fixtureCompany3 = {
  ...fixtureCompany,
  companyNo: "1500",
  name: "CEDAR",
  class: "C",
};

type E2EProperty = {
  companyNo: string;
  proNo: string;
  name: string;
  class: string;
  street: string;
  city: string;
  state: string;
  zip: string;
  phone: string;
  phone2: string;
  contact: string;
  noOfUnit: number;
  manager: string;
  pageMap: string;
  keyInfo: string;
  paintTime: string;
  comment1: string;
  comment2: string;
  memo: string;
  voided: boolean;
};

/** Returned in stored order. The street picker used to show this order as-is. */
let properties: E2EProperty[] = [
  {
    companyNo: "1000",
    proNo: "01",
    name: "Bldg A",
    class: "",
    street: "14755 NORTH VENTURA CANYON AVENUE BUILDING A1",
    city: "SHERMAN OAKS",
    state: "CA",
    zip: "91403",
    phone: "(818) 555-0191",
    phone2: "(818) 555-0143",
    contact: "MARIA GONZALEZ",
    noOfUnit: 24,
    manager: "MARIA GONZALEZ",
    pageMap: "LB 1984",
    keyInfo: "*2424",
    paintTime: "NAVAJO WHITE",
    comment1: "Pick up key from the rental office.",
    comment2: "Lock box 1984 on the front gate.",
    memo: "",
    voided: false,
  },
  {
    companyNo: "1000",
    proNo: "02",
    name: "Bldg B",
    class: "",
    street: "88 MAIN ST",
    city: "RANCHO SANTA MARGARITA",
    state: "CA",
    zip: "91335",
    phone: "(818) 555-0102",
    phone2: "",
    contact: "ROSA DIAZ",
    noOfUnit: 8,
    manager: "ROSA DIAZ",
    pageMap: "",
    keyInfo: "",
    paintTime: "",
    comment1: "",
    comment2: "",
    memo: "",
    voided: false,
  },
  {
    companyNo: "1500",
    proNo: "01",
    name: "Cedar Court",
    class: "",
    street: "100 ELM ROAD",
    city: "RESEDA",
    state: "CA",
    zip: "91335",
    phone: "(818) 555-0150",
    phone2: "",
    contact: "CEDAR DESK",
    noOfUnit: 4,
    manager: "CEDAR DESK",
    pageMap: "",
    keyInfo: "",
    paintTime: "",
    comment1: "",
    comment2: "",
    memo: "",
    voided: false,
  },
  {
    companyNo: "2000",
    proNo: "01",
    name: "Oak House",
    class: "",
    street: "10 OAK AVENUE",
    city: "VAN NUYS",
    state: "CA",
    zip: "91401",
    phone: "(818) 555-0201",
    phone2: "",
    contact: "OAK DESK",
    noOfUnit: 2,
    manager: "OAK DESK",
    pageMap: "office@bayside.example",
    keyInfo: "#1001",
    paintTime: "4400",
    comment1: "",
    comment2: "",
    memo: "",
    voided: false,
  },
  {
    companyNo: "2000",
    proNo: "02",
    name: "Pine House",
    class: "",
    street: "9 PINE STREET",
    city: "VAN NUYS",
    state: "CA",
    zip: "91401",
    phone: "(818) 555-0202",
    phone2: "",
    contact: "PINE DESK",
    noOfUnit: 2,
    manager: "PINE DESK",
    pageMap: "",
    keyInfo: "",
    paintTime: "",
    comment1: "",
    comment2: "",
    memo: "",
    voided: false,
  },
  {
    companyNo: "1000",
    proNo: "09",
    name: "Secco",
    class: "",
    street: "11334 W. Secco Canyon Hwy",
    city: "LOS ANGELES",
    state: "CA",
    zip: "91316",
    phone: "",
    phone2: "",
    contact: "SECCO DESK",
    noOfUnit: 12,
    manager: "SECCO DESK",
    pageMap: "",
    keyInfo: "",
    paintTime: "",
    comment1: "",
    comment2: "",
    memo: "",
    voided: false,
  },
];

const fixtureInvoice = {
  companyNo: "1000",
  proNo: "01",
  salesDate: "2026-01-15",
  invoice: 1,
  orderNo: 0,
  orderDate: null,
  orderMan: "MGR",
  salesUnit: "A1",
  salesSize: "",
  salesTotal: 250,
  salesPay: 0,
  salesBal: 250,
  payTotal: 0,
  balance: 250,
  salesTerm: "Net  7 Days",
  salesDue: null,
  custPoNo: "",
  discountOn: 0,
  discount: 0,
  depositRef: "",
  materialCost: 0,
  paintSupplyCo: "",
  remark1: "",
  remark2: "",
  status: "",
  voided: false,
  companyName: "ACME",
  propertyName: "Bldg A",
  propertyStreet: null,
};

const VIEW_ONLY_WRITE_ERROR =
  "Promas is in View-Only mode because the database is read-only. Click Retry once syncing finishes to make changes.";

const WRITE_COMMANDS = new Set([
  "save_sysdata",
  "save_company",
  "delete_company",
  "save_property",
  "save_employee",
  "delete_employee",
  "save_work_person",
  "delete_work_person",
  "save_job_description",
  "delete_job_description",
  "save_paint_supply_co",
  "delete_paint_supply_co",
  "save_unit_size",
  "delete_unit_size",
  "save_work_type",
  "delete_work_type",
  "save_invoice",
  "void_invoice",
  "save_cash_receipt",
  "delete_cash_receipt",
  "save_work_order",
  "void_work_order",
  "save_material",
  "delete_material",
  "save_estimate",
  "void_estimate",
  "save_form",
  "reindex_data_files",
  "import_dbf_folder",
  "import_database",
]);

function e2eDbMode(): "read-write" | "read-only" | "unreadable" {
  try {
    const mode = sessionStorage.getItem("e2e-db-mode");
    if (mode === "read-only" || mode === "unreadable") return mode;
  } catch {
    /* sessionStorage is missing when this module is read outside a document. */
  }
  return "read-write";
}

function e2eDbStatus() {
  const mode = e2eDbMode();
  const dbPath =
    mode === "unreadable"
      ? "C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db"
      : "C:\\mock\\promas.db";
  const reason =
    mode === "read-only"
      ? "The database file is read-only (it may be syncing or locked)."
      : mode === "unreadable"
        ? "The database file is missing or cannot be created: C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db."
        : "";
  return { mode, dbPath, reason };
}

export async function invoke<T = unknown>(
  cmd: string,
  _args?: Record<string, unknown>
): Promise<T> {
  if (cmd === "get_db_status") {
    return e2eDbStatus() as T;
  }
  if (cmd === "retry_db_open") {
    try {
      if (sessionStorage.getItem("e2e-retry-ok") === "1") {
        sessionStorage.setItem("e2e-db-mode", "read-write");
      }
    } catch {
      /* ignore */
    }
    return e2eDbStatus() as T;
  }
  if (WRITE_COMMANDS.has(cmd) && e2eDbMode() !== "read-write") {
    throw new Error(VIEW_ONLY_WRITE_ERROR);
  }
  if (cmd === "get_db_path") {
    return e2eDbStatus().dbPath as T;
  }
  if (cmd === "set_db_location") {
    const path = String(_args?.path ?? "C:\\mock\\promas.db");
    try {
      sessionStorage.setItem("e2e-db-mode", "read-write");
    } catch {
      /* ignore */
    }
    return { path, created: false } as T;
  }
  if (cmd === "get_backend_diagnostics") {
    return {
      dbPath: "C:\\mock\\promas.db",
      logDir: "C:\\mock\\logs",
      rustVersion: "rustc 1.80.0 (051478957 2024-07-21)",
      crateVersion: "2.0.0",
      targetTriple: "x86_64-pc-windows-msvc",
    } as T;
  }
  if (cmd === "open_log_dir") {
    return undefined as T;
  }
  if (cmd === "save_text_file") {
    return null as T;
  }
  if (cmd === "confirm_quit") {
    return undefined as T;
  }
  if (cmd === "get_sysdata") {
    return {
      company: "Test Co",
      address1: "",
      address2: "",
      city: "",
      zip: "",
      closeDate: null,
      nextInvoice: 2,
      nextOrder: 1,
      nextEstimate: 1,
      termsDays: 7,
      interestRate: 1.5,
    } as T;
  }
  if (cmd === "save_sysdata") {
    return undefined as T;
  }
  if (cmd === "list_forms") {
    return [] as T;
  }
  if (cmd === "save_form") {
    return undefined as T;
  }
  if (cmd === "list_invoices") {
    // Property 01 keeps the original open invoice. The other rows are only
    // for the cash ledger: unpaid invoices above paid ones, oldest first.
    return [
      fixtureInvoice,
      {
        ...fixtureInvoice,
        proNo: "02",
        salesDate: "2026-01-01",
        invoice: 3,
        salesTotal: 80,
        salesBal: 80,
        payTotal: 0,
        balance: 80,
      },
      {
        ...fixtureInvoice,
        proNo: "02",
        salesDate: "2026-03-01",
        invoice: 4,
        salesTotal: 40,
        salesBal: 40,
        payTotal: 0,
        balance: 40,
      },
      {
        ...fixtureInvoice,
        proNo: "02",
        salesDate: "2025-06-01",
        invoice: 5,
        salesTotal: 60,
        salesBal: 0,
        payTotal: 60,
        balance: 0,
      },
      {
        ...fixtureInvoice,
        proNo: "02",
        salesDate: "2026-02-01",
        invoice: 6,
        salesTotal: 90,
        salesBal: 0,
        payTotal: 90,
        balance: 0,
      },
    ] as T;
  }
  if (cmd === "list_companies") {
    const params = (_args?.params ?? {}) as { search?: string };
    const search = String(params.search ?? "");
    const companies = [fixtureCompany, fixtureCompany2, fixtureCompany3];
    if (!search.trim()) return companies as T;
    return companies.filter((company) => {
      const own = recordMatchesQuery(
        search,
        company.companyNo,
        company.name,
        company.phone,
        company.contact,
        company.street,
        company.city,
        company.zip
      );
      if (own) return true;
      return properties.some(
        (row) =>
          row.companyNo === company.companyNo &&
          recordMatchesQuery(
            search,
            row.proNo,
            row.name,
            row.street,
            row.city,
            row.state,
            row.zip,
            row.contact,
            row.manager
          )
      );
    }) as T;
  }
  if (cmd === "get_company") {
    const companyNo = String(_args?.companyNo ?? "").trim();
    const found = [fixtureCompany, fixtureCompany2, fixtureCompany3].find(
      (company) => company.companyNo === companyNo
    );
    return (found ?? null) as T;
  }
  if (cmd === "next_company_no") {
    return "1001" as T;
  }
  if (cmd === "save_company") {
    return undefined as T;
  }
  if (cmd === "save_property") {
    const property = (_args?.property ?? {}) as E2EProperty;
    const companyNo = String(property.companyNo ?? "").trim();
    const proNo = String(property.proNo ?? "").trim();
    const index = properties.findIndex(
      (row) => row.companyNo === companyNo && row.proNo === proNo
    );
    if (index >= 0) properties[index] = { ...properties[index], ...property };
    else properties.push({ ...property });
    return undefined as T;
  }
  if (cmd === "delete_company") {
    return undefined as T;
  }
  if (cmd === "list_properties") {
    const params = (_args?.params ?? {}) as {
      companyNo?: string;
      search?: string;
    };
    const companyNo = String(params.companyNo ?? "").trim();
    const search = String(params.search ?? "").trim();
    let rows = properties;
    if (companyNo) rows = rows.filter((row) => row.companyNo === companyNo);
    if (search) {
      rows = rows.filter((row) =>
        recordMatchesQuery(
          search,
          row.street,
          row.name,
          row.proNo,
          row.contact,
          row.manager,
          row.city,
          row.state,
          row.zip,
          row.phone,
          row.companyNo
        )
      );
    }
    return rows.map((row) => ({ ...row })) as T;
  }
  if (cmd === "list_employees" || cmd === "list_work_types") {
    return [] as T;
  }
  if (cmd === "save_employee") {
    return undefined as T;
  }
  if (cmd === "delete_employee") {
    return undefined as T;
  }
  if (cmd === "save_work_type") {
    return undefined as T;
  }
  if (cmd === "delete_work_type") {
    return undefined as T;
  }
  if (cmd === "list_work_persons") {
    return listWorkPersons() as T;
  }
  if (cmd === "save_work_person") {
    const person = (_args?.person ?? {}) as {
      name?: string;
      workerNo?: string;
      address?: string;
      phone?: string;
      active?: boolean;
      originalName?: string;
    };
    const name = String(person.name ?? "").trim();
    if (!name) throw new Error("Work person name required");
    const original = String(person.originalName ?? "").trim();
    const key = (original || name).toLowerCase();
    const workerNo = String(person.workerNo ?? "").trim();
    const stored = workPersons.find((p) => p.name.toLowerCase() === key);
    if (!workerNo && !(stored && !stored.workerNo.trim())) {
      throw new Error("ID number is required");
    }
    const existing = workPersons.find((p) => p.name.toLowerCase() === key);
    const keeping =
      !!existing && existing.workerNo.trim().toLowerCase() === workerNo.toLowerCase();
    if (
      workerNo &&
      !keeping &&
      workPersons.some(
        (p) =>
          p.name.toLowerCase() !== key &&
          p.workerNo.trim().toLowerCase() === workerNo.toLowerCase()
      )
    ) {
      throw new Error("Worker ID must be unique");
    }
    const next = {
      name,
      workerNo,
      address: String(person.address ?? ""),
      phone: String(person.phone ?? ""),
      active: person.active !== false,
    };
    const idx = workPersons.findIndex((p) => p.name.toLowerCase() === key);
    if (idx >= 0) workPersons[idx] = next;
    else workPersons.push(next);
    return listWorkPersons() as T;
  }
  if (cmd === "delete_work_person") {
    const name = String(_args?.name ?? "").trim().toLowerCase();
    workPersons = workPersons.filter((p) => p.name.toLowerCase() !== name);
    return listWorkPersons() as T;
  }
  if (cmd === "list_paint_supply_cos") {
    return [...paintSupplyCos] as T;
  }
  if (cmd === "save_paint_supply_co") {
    const name = String(_args?.name ?? "").trim();
    if (!name) throw new Error("Paint supply company required");
    if (!paintSupplyCos.some((row) => row.toLowerCase() === name.toLowerCase())) {
      paintSupplyCos.push(name);
    }
    return [...paintSupplyCos] as T;
  }
  if (cmd === "delete_paint_supply_co") {
    const name = String(_args?.name ?? "").trim().toLowerCase();
    paintSupplyCos = paintSupplyCos.filter((row) => row.toLowerCase() !== name);
    return [...paintSupplyCos] as T;
  }
  if (cmd === "list_unit_sizes") {
    return [...unitSizes] as T;
  }
  if (cmd === "save_unit_size") {
    const name = String(_args?.name ?? "").trim();
    if (!name) throw new Error("Unit size required");
    if (!unitSizes.some((row) => row.toLowerCase() === name.toLowerCase())) {
      unitSizes.push(name);
    }
    return [...unitSizes] as T;
  }
  if (cmd === "delete_unit_size") {
    const name = String(_args?.name ?? "").trim().toLowerCase();
    unitSizes = unitSizes.filter((row) => row.toLowerCase() !== name);
    return [...unitSizes] as T;
  }
  if (cmd === "report_paint_usage") {
    return [] as T;
  }
  if (cmd === "report_payroll") {
    const params = (_args?.params ?? {}) as { search?: string };
    const search = String(params.search ?? "").trim().toLowerCase();
    const rows = [
      {
        salesDate: "2026-01-15",
        invoice: 12,
        invoiceTotal: 250,
        materialCost: 40,
        propertyAddress: "1105 MAPLE ST.",
        jobDescription: "Jose hallway payroll",
        salesUnit: "A1",
        companyNo: "1000",
        proNo: "01",
        worker: "jose ramirez",
      },
      {
        salesDate: "2026-02-02",
        invoice: 13,
        invoiceTotal: 80,
        materialCost: 10,
        propertyAddress: "220 OAK AVE.",
        jobDescription: "Ana closet payroll",
        salesUnit: "B2",
        companyNo: "1000",
        proNo: "01",
        worker: "ana cruz",
      },
    ].filter((row) => recordMatchesQuery(search, row.worker, row.propertyAddress, row.jobDescription));
    return rows.map(({ worker: _worker, ...row }) => row) as T;
  }
  if (cmd === "list_work_orders") {
    return [
      {
        companyNo: "1000",
        proNo: "01",
        orderDate: "2026-02-01",
        orderNo: 7,
        workDate: "2026-02-02",
        orderUnit: "A1",
        orderSize: "",
        orderMan: "MGR",
        orderBy: "",
        custPoNo: "",
        remark1: "",
        remark2: "",
        status: "",
        voided: false,
        companyName: "ACME",
        propertyName: "Bldg A",
      },
    ] as T;
  }
  if (cmd === "save_work_order") {
    return 8 as T;
  }
  if (cmd === "void_work_order") {
    return undefined as T;
  }
  if (cmd === "get_work_order") {
    return {
      order: {
        companyNo: "1000",
        proNo: "01",
        orderDate: "2026-02-01",
        orderNo: 7,
        workDate: "2026-02-02",
        orderUnit: "A1",
        orderSize: "",
        orderMan: "MGR",
        orderBy: "",
        custPoNo: "",
        remark1: "",
        remark2: "",
        status: "",
        voided: false,
        companyName: "ACME",
        propertyName: "Bldg A",
      },
      lines: [
        {
          companyNo: "1000",
          proNo: "01",
          orderDate: "2026-02-01",
          orderNo: 7,
          lineNo: 1,
          codeNo: "*",
          description: "Prep",
          workType: "P",
          price: 100,
        },
      ],
    } as T;
  }
  if (cmd === "list_estimates") {
    return [
      {
        id: 5,
        companyNo: "1000",
        estDate: "2026-03-01",
        estNo: 12,
        formNo: "EST-1",
        memo: "",
        status: "",
        voided: false,
      },
    ] as T;
  }
  if (cmd === "save_estimate") {
    return 13 as T;
  }
  if (cmd === "void_estimate") {
    return undefined as T;
  }
  if (cmd === "save_cash_receipt") {
    return undefined as T;
  }
  if (cmd === "delete_cash_receipt") {
    return undefined as T;
  }
  if (cmd === "list_cash_receipts") {
    return [] as T;
  }
  if (cmd === "list_materials") {
    const params = (_args?.params ?? {}) as { search?: string };
    const search = String(params.search ?? "").trim().toLowerCase();
    const rows = [
      {
        id: 1,
        empNo: "Jose Ramirez",
        description: "Jose drop cloths",
        matDate: "2026-02-01",
        amount: 18.5,
        status: "",
        voided: false,
        empName: "Jose Ramirez",
      },
      {
        id: 2,
        empNo: "Inactive Ian",
        description: "Ian tape",
        matDate: "2026-02-02",
        amount: 4,
        status: "",
        voided: false,
        empName: "Inactive Ian",
      },
    ].filter((row) => recordMatchesQuery(search, row.empNo, row.description, row.empName));
    return rows.map((row) => ({ ...row })) as T;
  }
  if (cmd === "save_material") {
    return undefined as T;
  }
  if (cmd === "delete_material") {
    return undefined as T;
  }
  if (cmd === "report_aging") {
    return [] as T;
  }
  if (cmd === "report_sales_analysis") {
    return [
      {
        salesDate: "2026-01-15",
        invoice: 1,
        companyNo: "1000",
        proNo: "01",
        salesAmount: 250,
        deposit: 50,
        salesBal: 200,
        payTotal: 80,
        balance: 120,
        payments: [
          { payDate: null, checkNo: "D-100", amount: 50 },
          { payDate: "2026-01-20", checkNo: "CHK-2001", amount: 80 },
        ],
      },
    ] as T;
  }
  if (cmd === "report_missing_invoices") {
    return [] as T;
  }
  if (cmd === "report_worker_wages") {
    return [] as T;
  }
  if (cmd === "get_invoice") {
    return {
      invoice: fixtureInvoice,
      lines: [
        {
          companyNo: "1000",
          proNo: "01",
          salesDate: "2026-01-15",
          invoice: 1,
          lineNo: 1,
          codeNo: "*",
          description: "Paint",
          workDate: "2026-01-15",
          workType: "P",
          price: 250,
          empNo: "Jose Ramirez",
          empPrice: 0,
          commission: 65,
          status: "",
        },
      ],
    } as T;
  }
  if (cmd === "save_invoice") {
    return 2 as T;
  }
  if (cmd === "void_invoice") {
    return undefined as T;
  }
  if (cmd === "list_job_descriptions") {
    return jobDescriptions.map((job) => ({ ...job })) as T;
  }
  if (cmd === "save_job_description") {
    const job = (_args?.job ?? {}) as JobDescription;
    const description = String(job.description ?? "").trim();
    if (!description) throw new Error("Job description required");
    const original = String(job.originalDescription ?? "").trim();
    const key = (original || description).toLowerCase();
    const next = { ...job, description, originalDescription: "" };
    const idx = jobDescriptions.findIndex((row) => row.description.toLowerCase() === key);
    if (idx >= 0) jobDescriptions[idx] = next;
    else jobDescriptions.push(next);
    return jobDescriptions.map((row) => ({ ...row })) as T;
  }
  if (cmd === "delete_job_description") {
    const description = String(_args?.description ?? "").trim().toLowerCase();
    jobDescriptions = jobDescriptions.filter(
      (row) => row.description.toLowerCase() !== description
    );
    return jobDescriptions.map((row) => ({ ...row })) as T;
  }
  throw new Error(`E2E mock: unhandled invoke "${cmd}"`);
}
