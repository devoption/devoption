import { Select } from '@base-ui/react/select';

export interface SelectOption<Value extends string = string> {
    value: Value;
    label: string;
    disabled?: boolean;
}

interface Props<Value extends string> {
    id?: string;
    name?: string;
    'aria-label'?: string;
    'aria-describedby'?: string;
    'aria-invalid'?: boolean;
    value: Value;
    options: readonly SelectOption<Value>[];
    onValueChange: (value: Value) => void;
    placeholder?: string;
    disabled?: boolean;
    size?: 'compact' | 'regular';
    tone?: 'field' | 'surface';
    monospace?: boolean;
    className?: string;
}

export function AppSelect<Value extends string>({
    id,
    name,
    'aria-label': label,
    'aria-describedby': describedBy,
    'aria-invalid': invalid,
    value,
    options,
    onValueChange,
    placeholder = 'Select an option',
    disabled,
    size = 'regular',
    tone = 'field',
    monospace = false,
    className = '',
}: Props<Value>) {
    const displayValue = options.find((option) => option.value === value)?.label ?? (value || placeholder);

    return (
        <Select.Root<Value>
            name={name}
            value={value}
            items={options}
            onValueChange={(next) => {
                if (next !== null && next !== value) onValueChange(next);
            }}
            disabled={disabled}
            modal={false}
        >
            <Select.Trigger
                id={id}
                type="button"
                aria-label={label}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                title={displayValue}
                data-size={size}
                data-tone={tone}
                data-mono={monospace || undefined}
                className={`app-select-trigger ${className}`}
            >
                <Select.Value className="app-select-value">{displayValue}</Select.Value>
                <Select.Icon className="app-select-chevron" aria-hidden="true">
                    <svg viewBox="0 0 16 16" fill="none" width="16" height="16">
                        <path
                            d="m4 6 4 4 4-4"
                            stroke="currentColor"
                            strokeWidth="1.5"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                        />
                    </svg>
                </Select.Icon>
            </Select.Trigger>

            <Select.Portal>
                <Select.Positioner
                    align="start"
                    alignItemWithTrigger={false}
                    sideOffset={6}
                    className="app-select-positioner"
                >
                    <Select.Popup className="app-select-popup" data-mono={monospace || undefined}>
                        <Select.List>
                            {options.map((option) => (
                                <Select.Item
                                    key={option.value}
                                    value={option.value}
                                    disabled={option.disabled}
                                    className="app-select-option"
                                >
                                    <Select.ItemText className="app-select-option-label">
                                        {option.label}
                                    </Select.ItemText>
                                    <Select.ItemIndicator className="app-select-indicator" aria-hidden="true">
                                        <svg viewBox="0 0 16 16" fill="none" width="16" height="16">
                                            <path
                                                d="m3.5 8 3 3 6-6"
                                                stroke="currentColor"
                                                strokeWidth="1.75"
                                                strokeLinecap="round"
                                                strokeLinejoin="round"
                                            />
                                        </svg>
                                    </Select.ItemIndicator>
                                </Select.Item>
                            ))}
                        </Select.List>
                    </Select.Popup>
                </Select.Positioner>
            </Select.Portal>
        </Select.Root>
    );
}
