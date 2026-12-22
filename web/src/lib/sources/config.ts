// Helpers for source configuration forms (schemas come from `GET /sources`).

import type {
	ConfigBudget,
	ConfigField,
	FieldInput,
	JsonValue,
	SourceMeta
} from '#lib/api/types.ts';

export type ConfigValue = string | number | boolean | null;
export type ConfigValues = Record<string, ConfigValue>;

type NumberInput = Extract<FieldInput, { type: 'number' }>;

/**
 * A number field shown as a slider. Its positions run from `min` to `max`; a field whose 0 has
 * a meaning of its own (`zero`, such as "Auto") has one more before them, a step below `min`,
 * which stands for that 0.
 */
export function sliderScale(input: NumberInput) {
	const [min, max, step] = [input.min ?? 0, input.max ?? 100, input.step ?? 1];
	const first = input.zero === null ? min : min - step;
	return {
		min: first,
		max,
		step,
		/** The slider's position for a value. */
		position: (value: number) => (input.zero !== null && value === 0 ? first : value),
		/** The value at a position of the slider. */
		value: (position: number) => (input.zero !== null && position < min ? 0 : position),
		/** What the slider shows for a value: the number, or what 0 means. */
		label: (value: number) => (input.zero !== null && value === 0 ? input.zero : String(value))
	};
}

/** Form values for `fields`, taken from `config` or the field defaults. */
export function initialValues(fields: readonly ConfigField[], config?: JsonValue): ConfigValues {
	const current =
		config && typeof config === 'object' && !Array.isArray(config)
			? (config as Record<string, JsonValue>)
			: {};
	const values: ConfigValues = {};
	for (const field of fields) {
		const raw = current[field.key] ?? field.default ?? null;
		values[field.key] = normalize(field, raw);
	}
	return values;
}

function normalize(field: ConfigField, raw: JsonValue | null): ConfigValue {
	switch (field.input.type) {
		case 'boolean':
			return raw === true;
		case 'number':
			return typeof raw === 'number' ? raw : null;
		default:
			return typeof raw === 'string' ? raw : raw === null ? '' : String(raw);
	}
}

/** The value a field has when nothing was chosen: its default, else empty. */
function unset(field: ConfigField): ConfigValue {
	return normalize(field, field.default ?? null);
}

/** Whether the field holds something other than its default. */
export function isSet(field: ConfigField, value: ConfigValue | undefined): boolean {
	const current = typeof value === 'string' ? value.trim() : (value ?? null);
	return current !== unset(field);
}

export interface FieldSection {
	/** The section's heading; `null` for fields outside any group. */
	group: string | null;
	fields: ConfigField[];
}

/** The fields in order, cut into runs of neighbours with the same `group`. */
export function fieldSections(fields: readonly ConfigField[]): FieldSection[] {
	const sections: FieldSection[] = [];
	for (const field of fields) {
		const last = sections.at(-1);
		if (last && last.group === field.group) last.fields.push(field);
		else sections.push({ group: field.group, fields: [field] });
	}
	return sections;
}

export interface FieldRow {
	/** The line's heading; `null` for a field on a line of its own. */
	row: string | null;
	fields: ConfigField[];
}

/** The fields in order, cut into lines: neighbours with the same `row` share one. */
export function fieldRows(fields: readonly ConfigField[]): FieldRow[] {
	const rows: FieldRow[] = [];
	for (const field of fields) {
		const last = rows.at(-1);
		if (last && field.row !== null && last.row === field.row) last.fields.push(field);
		else rows.push({ row: field.row, fields: [field] });
	}
	return rows;
}

/** A number field's name in messages: its row and its label (`ConfigField::name`). */
function fieldName(field: ConfigField): string {
	return field.row ? `${field.row}: ${field.label}` : field.label;
}

export interface RangeProblem {
	/** The field below its floor. */
	key: string;
	/** The field it must be at least. */
	other: string;
	/** The message, naming the field by its row and label (as the server does). */
	message: string;
	/** The message for the field's own line, by its label alone. */
	local: string;
}

/**
 * Number fields below the field they must be at least (`at_least`) while both are set, with
 * the server's message for each, so the form can say so before saving.
 */
export function rangeProblems(
	fields: readonly ConfigField[],
	values: ConfigValues
): RangeProblem[] {
	const problems: RangeProblem[] = [];
	for (const field of fields) {
		const floorKey = field.input.type === 'number' ? field.input.at_least : null;
		if (!floorKey) continue;
		const value = values[field.key];
		const floor = values[floorKey];
		if (typeof value !== 'number' || typeof floor !== 'number' || !(value < floor)) continue;
		const other = fields.find((candidate) => candidate.key === floorKey);
		const otherName = !other
			? 'its minimum'
			: other.row !== null && other.row === field.row
				? other.label
				: fieldName(other);
		const rest = `must be at least ${otherName}`;
		problems.push({
			key: field.key,
			other: floorKey,
			message: `${fieldName(field)} ${rest}`,
			local: `${field.label} ${rest}`
		});
	}
	return problems;
}

/** By how many characters a config is over its source's limit; 0 when it fits. */
export function overBudget(budget: ConfigBudget | null | undefined): number {
	return budget ? Math.max(0, budget.used - budget.limit) : 0;
}

/**
 * The config object to send. Empty values and values equal to the field's default are
 * omitted: the server applies the defaults.
 */
export function toConfig(
	fields: readonly ConfigField[],
	values: ConfigValues
): Record<string, JsonValue> {
	const config: Record<string, JsonValue> = {};
	for (const field of fields) {
		const value = values[field.key];
		if (value === null || value === undefined) continue;
		if (typeof value === 'string' && value.trim() === '') continue;
		if (typeof value === 'number' && Number.isNaN(value)) continue;
		if (field.default !== null && !isSet(field, value)) continue;
		config[field.key] = typeof value === 'string' ? value.trim() : value;
	}
	return config;
}

/** Whether the source can be added with its defaults (every required field has one). */
export function addableWithDefaults(source: SourceMeta): boolean {
	return missingRequired(source.fields, initialValues(source.fields)) === null;
}

/**
 * The source a new feed widget starts with: `preferred` when the server has it and it needs
 * no setup, else the first source that needs none, else `undefined`.
 */
export function initialSource(
	sources: readonly SourceMeta[],
	preferred?: string
): SourceMeta | undefined {
	const addable = sources.filter(addableWithDefaults);
	return addable.find((source) => source.id === preferred) ?? addable[0];
}

/** First client-side problem with the values, if any (the server validates fully). */
export function missingRequired(
	fields: readonly ConfigField[],
	values: ConfigValues
): string | null {
	for (const field of fields) {
		if (!field.required || field.default !== null) continue;
		const value = values[field.key];
		if (value === null || value === undefined || (typeof value === 'string' && !value.trim())) {
			return `${field.label} is required`;
		}
	}
	return null;
}
