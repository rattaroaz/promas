export async function open() {
  try {
    const picked = sessionStorage.getItem("e2e-pick-db");
    if (picked) return picked;
  } catch {
    /* ignore */
  }
  return null;
}

export async function save() {
  return null;
}

export async function ask() {
  return false;
}
