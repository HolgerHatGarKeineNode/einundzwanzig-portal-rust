"""--schema: catalog snapshot of a database, its diff against another, and the planted-mutation probe.

A snapshot maps class -> object key -> properties, read from pg_catalog (never
from the base itself, always from a clone). Classes: table, column, column-order,
index, constraint, sequence, view, function, trigger, type, extension. Child
objects (columns, indexes, constraints, triggers, owned sequences) carry the
table they belong to in "table"; when the table itself is missing on one side
only the table is reported, with the number of children it takes along.

Normalization (one): a PG18 NOT NULL constraint (contype 'n') is keyed by its
column, not its name, and an auto-generated name (<anything>_not_null[<digits>])
compares as "<auto>". PG18 names it <table>_<column>_not_null when the column is
created, and a renamed table keeps the old name, so the name says nothing about
the schema. A hand-chosen name still compares.
"""

from __future__ import annotations

import json
import re

from .errors import HarnessError

SYSTEM_SCHEMAS = ("n.nspname not in ('pg_catalog', 'information_schema') "
                  "and n.nspname not like 'pg_toast%' and n.nspname not like 'pg_temp%'")
AUTO_NOT_NULL = re.compile(r".+_not_null\d*")
CLASSES = ("extension", "type", "table", "column", "column-order", "index", "constraint",
           "sequence", "view", "function", "trigger")
NORMALIZATIONS = {
    "not-null-name": "PG18 NOT NULL constraints are keyed by column; an auto-generated name (*_not_null[N]) "
                     "compares as <auto>: PG18 derives it from the table name at creation and a renamed table keeps it",
    "column-order": "only the relative order of the columns both sides have is compared, so one missing column "
                    "is one difference, not one per shifted position",
}

QUERIES = {
    "tables": f"""
        select n.nspname, c.relname, c.relkind::text, c.relpersistence::text, c.relrowsecurity
        from pg_class c join pg_namespace n on n.oid = c.relnamespace
        where c.relkind in ('r', 'p') and {SYSTEM_SCHEMAS}""",
    "columns": f"""
        select n.nspname, c.relname, a.attname, a.attnum, format_type(a.atttypid, a.atttypmod), a.attnotnull,
               pg_get_expr(d.adbin, d.adrelid), a.attidentity::text, a.attgenerated::text,
               case when a.attcollation <> t.typcollation then co.collname end
        from pg_attribute a
        join pg_class c on c.oid = a.attrelid
        join pg_namespace n on n.oid = c.relnamespace
        join pg_type t on t.oid = a.atttypid
        left join pg_attrdef d on d.adrelid = a.attrelid and d.adnum = a.attnum
        left join pg_collation co on co.oid = a.attcollation
        where c.relkind in ('r', 'p') and a.attnum > 0 and not a.attisdropped and {SYSTEM_SCHEMAS}""",
    "indexes": f"""
        select n.nspname, t.relname, i.relname, pg_get_indexdef(i.oid)
        from pg_index x
        join pg_class i on i.oid = x.indexrelid
        join pg_class t on t.oid = x.indrelid
        join pg_namespace n on n.oid = i.relnamespace
        where {SYSTEM_SCHEMAS}""",
    "constraints": f"""
        select n.nspname, c.relname, k.conname, k.contype::text, pg_get_constraintdef(k.oid),
               (select string_agg(a.attname, ',' order by a.attnum) from pg_attribute a
                where a.attrelid = k.conrelid and a.attnum = any(k.conkey))
        from pg_constraint k
        join pg_class c on c.oid = k.conrelid
        join pg_namespace n on n.oid = k.connamespace
        where k.conrelid <> 0 and {SYSTEM_SCHEMAS}""",
    "sequences": f"""
        select n.nspname, c.relname, format_type(s.seqtypid, null), s.seqstart, s.seqincrement, s.seqmin,
               s.seqmax, s.seqcache, s.seqcycle,
               (select tn.nspname || '.' || tc.relname || '.' || a.attname
                from pg_depend d
                join pg_class tc on tc.oid = d.refobjid
                join pg_namespace tn on tn.oid = tc.relnamespace
                join pg_attribute a on a.attrelid = d.refobjid and a.attnum = d.refobjsubid
                where d.classid = 'pg_class'::regclass and d.objid = c.oid
                  and d.refclassid = 'pg_class'::regclass and d.deptype in ('a', 'i') limit 1)
        from pg_sequence s
        join pg_class c on c.oid = s.seqrelid
        join pg_namespace n on n.oid = c.relnamespace
        where {SYSTEM_SCHEMAS}""",
    "views": f"""
        select n.nspname, c.relname, c.relkind::text, pg_get_viewdef(c.oid)
        from pg_class c join pg_namespace n on n.oid = c.relnamespace
        where c.relkind in ('v', 'm') and {SYSTEM_SCHEMAS}""",
    "functions": f"""
        select n.nspname, p.proname, pg_get_function_identity_arguments(p.oid), md5(pg_get_functiondef(p.oid))
        from pg_proc p join pg_namespace n on n.oid = p.pronamespace
        where p.prokind in ('f', 'p') and {SYSTEM_SCHEMAS}
          and not exists (select 1 from pg_depend d where d.objid = p.oid and d.deptype = 'e')""",
    "triggers": f"""
        select n.nspname, c.relname, g.tgname, pg_get_triggerdef(g.oid)
        from pg_trigger g
        join pg_class c on c.oid = g.tgrelid
        join pg_namespace n on n.oid = c.relnamespace
        where not g.tgisinternal and {SYSTEM_SCHEMAS}""",
    "types": f"""
        select n.nspname, t.typname, t.typtype::text,
               (select string_agg(e.enumlabel, ',' order by e.enumsortorder) from pg_enum e where e.enumtypid = t.oid),
               case when t.typtype = 'd' then format_type(t.typbasetype, t.typtypmod) end
        from pg_type t join pg_namespace n on n.oid = t.typnamespace
        where t.typtype in ('e', 'd') and {SYSTEM_SCHEMAS}""",
    "extensions": "select extname, extversion from pg_extension",
}


def qualified(schema, name):
    return name if schema == "public" else f"{schema}.{name}"


def build_snapshot(rows):
    """rows: {query name: list of rows} (QUERIES) -> snapshot."""
    snap = {cls: {} for cls in CLASSES}
    for nsp, rel, kind, persistence, rls in rows["tables"]:
        snap["table"][qualified(nsp, rel)] = {"kind": kind, "persistence": persistence, "row_security": rls}
    positions = {}
    for nsp, rel, col, num, typ, notnull, default, identity, generated, collation in rows["columns"]:
        table = qualified(nsp, rel)
        snap["column"][f"{table}.{col}"] = {"table": table, "type": typ, "not_null": notnull, "default": default,
                                            "identity": identity or None, "generated": generated or None,
                                            "collation": collation}
        positions.setdefault(table, []).append((num, col))
    for table, cols in positions.items():
        snap["column-order"][table] = {"table": table, "order": [c for _, c in sorted(cols)]}
    for nsp, rel, name, definition in rows["indexes"]:
        table = qualified(nsp, rel)
        snap["index"][f"{table}.{name}"] = {"table": table, "definition": definition}
    for nsp, rel, name, contype, definition, columns in rows["constraints"]:
        table = qualified(nsp, rel)
        if contype == "n":
            key = f"{table}.<not-null:{columns}>"
            name = "<auto>" if AUTO_NOT_NULL.fullmatch(name) else name
            snap["constraint"][key] = {"table": table, "type": contype, "definition": definition, "name": name}
        else:
            snap["constraint"][f"{table}.{name}"] = {"table": table, "type": contype, "definition": definition}
    for nsp, name, typ, start, inc, smin, smax, cache, cycle, owned_by in rows["sequences"]:
        props = {"data_type": typ, "start": start, "increment": inc, "min": smin, "max": smax, "cache": cache,
                 "cycle": cycle, "owned_by": None}
        if owned_by:
            o_nsp, o_rel, o_col = owned_by.split(".", 2)
            props["table"] = qualified(o_nsp, o_rel)
            props["owned_by"] = f"{props['table']}.{o_col}"
        snap["sequence"][qualified(nsp, name)] = props
    for nsp, name, kind, definition in rows["views"]:
        snap["view"][qualified(nsp, name)] = {"kind": kind, "definition": definition}
    for nsp, name, args, digest in rows["functions"]:
        snap["function"][f"{qualified(nsp, name)}({args})"] = {"definition_md5": digest}
    for nsp, rel, name, definition in rows["triggers"]:
        table = qualified(nsp, rel)
        snap["trigger"][f"{table}.{name}"] = {"table": table, "definition": definition}
    for nsp, name, typtype, labels, base in rows["types"]:
        snap["type"][qualified(nsp, name)] = {"kind": typtype, "labels": labels, "base": base}
    for name, version in rows["extensions"]:
        snap["extension"][name] = {"version": version}
    return snap


def snapshot(db, database):
    return build_snapshot({name: db.rows(database, query) for name, query in QUERIES.items()})


# --- exclusions ---------------------------------------------------------------

APPLIES = ("both", "new-only")


def load_exclusions(path):
    with open(path, encoding="utf-8") as fh:
        entries = json.load(fh).get("entries", [])
    for i, entry in enumerate(entries):
        if not entry.get("table") or not entry.get("reason") or entry.get("applies") not in APPLIES:
            raise HarnessError(f"schema-exclusions.json entry {i} needs table, applies ({'|'.join(APPLIES)}) and reason")
        unknown = sorted(set(entry) - {"table", "applies", "reason"})
        if unknown:
            raise HarnessError(f"schema-exclusions.json entry {i} has unknown keys {unknown}")
    return entries


def resolve_exclusions(left, right, entries):
    """Returns (excluded table names, report rows, problems).

    `both` excludes the table wherever it exists. `new-only` excludes a table the right side
    (the candidate) adds under its own name, and only while the left side (the reference) has no
    table of that name: a new table that collides with a reference table is a schema difference,
    never noise."""
    excluded, rows, problems = set(), [], []
    for entry in entries:
        table = entry["table"]
        on_left, on_right = table in left["table"], table in right["table"]
        if entry["applies"] == "new-only" and on_left:
            problems.append({"class": "exclusion", "object": table, "kind": "collides-with-reference", "property": None,
                             "left": "table exists on the reference", "right": entry["reason"]})
            continue
        sides = [s for s, present in (("left", on_left), ("right", on_right)) if present]
        if sides:
            excluded.add(table)
        rows.append({**entry, "present_on": sides})
    return excluded, rows, problems


# --- diff ---------------------------------------------------------------------

def _table_of(cls, key, props):
    return key if cls == "table" else props.get("table")


def diff_snapshots(left, right, excluded=frozenset()):
    """Return (differences, excluded object count). Left is the reference, right the candidate."""
    differences, skipped = [], 0
    one_sided = {t for t in set(left["table"]) ^ set(right["table"])}
    for cls in CLASSES:
        lo, ro = left.get(cls, {}), right.get(cls, {})
        for key in sorted(set(lo) | set(ro)):
            props_l, props_r = lo.get(key), ro.get(key)
            table = _table_of(cls, key, props_l or props_r)
            if table in excluded:
                skipped += 1
                continue
            if cls != "table" and table in one_sided:
                continue
            if props_l is None or props_r is None:
                entry = {"class": cls, "object": key, "kind": "missing-on-right" if props_r is None else "missing-on-left",
                         "property": None, "left": props_l, "right": props_r}
                if cls == "table":
                    entry["children"] = sum(1 for c in CLASSES[CLASSES.index("column"):]
                                            for k, p in (left if props_r is None else right).get(c, {}).items()
                                            if p.get("table") == key)
                differences.append(entry)
                continue
            if cls == "column-order":
                common = set(props_l["order"]) & set(props_r["order"])
                order_l = [c for c in props_l["order"] if c in common]
                order_r = [c for c in props_r["order"] if c in common]
                if order_l != order_r:
                    differences.append({"class": cls, "object": key, "kind": "changed", "property": "order",
                                        "left": order_l, "right": order_r})
                continue
            for prop in sorted(set(props_l) | set(props_r)):
                if prop == "table":
                    continue
                if props_l.get(prop) != props_r.get(prop):
                    differences.append({"class": cls, "object": key, "kind": "changed", "property": prop,
                                        "left": props_l.get(prop), "right": props_r.get(prop)})
    return differences, skipped


def classes_summary(differences):
    """'column:changed:type=3,table:missing-on-left=2' style histogram, sorted."""
    counts = {}
    for d in differences:
        label = f"{d['class']}:{d['kind']}" + (f":{d['property']}" if d["property"] else "")
        counts[label] = counts.get(label, 0) + 1
    return counts


def identity(d):
    return (d["class"], d["object"], d["kind"], d["property"])


# --- planted mutations (--schema-mutation-probe) --------------------------------

PROBE_TABLE = "parity_probe_extra"
FK_DELETE = re.compile(r" ON DELETE (CASCADE|SET NULL|SET DEFAULT|RESTRICT|NO ACTION)")


def _quote(name):
    return '"' + name.replace('"', '""') + '"'


def plan_mutations(snap, avoid_tables=frozenset()):
    """Choose one target per planted mutation from the snapshot of the clone to mutate.

    Each target is picked so that the mutation changes exactly the expected objects:
    a column that no index, constraint or view uses; an index that backs no constraint.
    Returns a list of {kind, sql, expect: [identity], silent?}. Deterministic (sorted)."""
    tables = sorted(t for t in snap["table"] if t not in avoid_tables and "." not in t)
    used = set()
    for props in snap["index"].values():
        used.update(_index_columns(props))
    for key, props in snap["constraint"].items():
        if props["type"] != "n":
            used.update(_constraint_columns(props))
    def free_columns(pred):
        out = []
        for key, props in sorted(snap["column"].items()):
            table, col = props["table"], key[len(props["table"]) + 1:]
            if table in tables and (table, col) not in used and props["identity"] is None and props["generated"] is None \
                    and pred(props):
                out.append((table, col, props))
        return out
    taken = set()
    def pick(candidates, what):
        for cand in candidates:
            if (cand[0], cand[1]) not in taken:
                taken.add((cand[0], cand[1]))
                return cand
        raise HarnessError(f"schema probe: no target for {what}")

    plan = []
    t, c, _ = pick(free_columns(lambda p: not p["not_null"]), "drop-column")
    plan.append({"kind": "drop-column", "sql": f"ALTER TABLE {_quote(t)} DROP COLUMN {_quote(c)}",
                 "expect": [("column", f"{t}.{c}", "missing-on-right", None)]})
    t, c, _ = pick(free_columns(lambda p: p["type"].startswith("character varying") and p["default"] is None),
                   "change-type")
    plan.append({"kind": "change-type", "sql": f"ALTER TABLE {_quote(t)} ALTER COLUMN {_quote(c)} TYPE text",
                 "expect": [("column", f"{t}.{c}", "changed", "type")]})
    t, c, _ = pick(free_columns(lambda p: p["type"] in ("integer", "bigint") and p["default"] is None), "set-default")
    plan.append({"kind": "set-default", "sql": f"ALTER TABLE {_quote(t)} ALTER COLUMN {_quote(c)} SET DEFAULT 7",
                 "expect": [("column", f"{t}.{c}", "changed", "default")]})
    t, c, _ = pick(free_columns(lambda p: p["not_null"] and p["default"] is None), "drop-not-null")
    plan.append({"kind": "drop-not-null", "sql": f"ALTER TABLE {_quote(t)} ALTER COLUMN {_quote(c)} DROP NOT NULL",
                 "expect": [("column", f"{t}.{c}", "changed", "not_null"),
                            ("constraint", f"{t}.<not-null:{c}>", "missing-on-right", None)]})

    backing = {_constraint_index_name(k, p) for k, p in snap["constraint"].items() if p["type"] in ("p", "u", "x")}
    idx = next(((k, p) for k, p in sorted(snap["index"].items())
                if p["table"] in tables and k not in backing), None)
    if idx is None:
        raise HarnessError("schema probe: no target for drop-index")
    name = idx[0][len(idx[1]["table"]) + 1:]
    plan.append({"kind": "drop-index", "sql": f"DROP INDEX {_quote(name)}", "expect": [("index", idx[0], "missing-on-right", None)]})

    fk = next(((k, p) for k, p in sorted(snap["constraint"].items()) if p["type"] == "f" and p["table"] in tables), None)
    if fk is None:
        raise HarnessError("schema probe: no target for fk-action")
    key, props = fk
    match = FK_DELETE.search(props["definition"])
    new_action = "RESTRICT" if match and match.group(1) == "CASCADE" else "CASCADE"
    new_def = FK_DELETE.sub("", props["definition"]) + f" ON DELETE {new_action}"
    con = key[len(props["table"]) + 1:]
    plan.append({"kind": "fk-action",
                 "sql": f"ALTER TABLE {_quote(props['table'])} DROP CONSTRAINT {_quote(con)}, "
                        f"ADD CONSTRAINT {_quote(con)} {new_def}",
                 "expect": [("constraint", key, "changed", "definition")]})

    seq = next((k for k, p in sorted(snap["sequence"].items()) if p.get("table") in tables), None)
    if seq is None:
        raise HarnessError("schema probe: no target for sequence-increment")
    plan.append({"kind": "sequence-increment", "sql": f"ALTER SEQUENCE {_quote(seq)} INCREMENT BY 7",
                 "expect": [("sequence", seq, "changed", "increment")]})

    plan.append({"kind": "add-table", "sql": f"CREATE TABLE {PROBE_TABLE} (id integer)",
                 "expect": [("table", PROBE_TABLE, "missing-on-left", None)]})

    # Negative control for the one normalization: a renamed auto NOT NULL constraint must stay silent.
    nn = next(((k, p) for k, p in sorted(snap["constraint"].items())
               if p["type"] == "n" and p["table"] in tables
               and (p["table"], k.split("<not-null:", 1)[1][:-1]) not in taken), None)
    if nn is None:
        raise HarnessError("schema probe: no target for rename-not-null")
    nn_col = nn[0].split("<not-null:", 1)[1][:-1]
    plan.append({"kind": "rename-not-null (must stay silent)",
                 "sql": f"ALTER TABLE {_quote(nn[1]['table'])} RENAME CONSTRAINT "
                        f"{_quote(nn[1]['table'] + '_' + nn_col + '_not_null')} TO {_quote('legacy_' + nn_col + '_not_null')}",
                 "expect": []})
    return plan


def _index_columns(props):
    """(table, column) pairs an index definition mentions: the parenthesised column list and any predicate."""
    table = props["table"]
    body = props["definition"].split(" USING ", 1)[-1]
    return {(table, ident) for ident in re.findall(r"[A-Za-z_][A-Za-z0-9_]*", body)}


def _constraint_columns(props):
    table = props["table"]
    return {(table, ident) for ident in re.findall(r"[A-Za-z_][A-Za-z0-9_]*", props["definition"].split(" REFERENCES ")[0])}


def _constraint_index_name(key, props):
    return key  # a PK/UNIQUE constraint's index carries the constraint's name: same "<table>.<name>" key
