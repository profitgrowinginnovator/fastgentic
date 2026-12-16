import { Text, View } from "react-native";
import { JSONUIProvider, Renderer, type ComponentRenderProps } from "@json-render/react-native";
import { updateSignedPresentation, sourcedPresentationKinds, type ChartProps, type FeedbackProps, type MetricProps } from "@fastgentic/react/presentation-contract";

const sourcedFallbacks = Object.fromEntries(sourcedPresentationKinds.map(kind => [kind,
  ({ element: { props } }: ComponentRenderProps<{ title: string }>) => (
    <View><Text accessibilityRole="header">{props.title}</Text><Text>Open the web workspace to view details.</Text></View>
  ),
]));

const registry = {
  ...sourcedFallbacks,
  PagedTable: () => <Text>Open the web workspace to view record pages.</Text>,
  ConversationTable: () => <Text>Open the web workspace to view conversation history.</Text>,
  Accordion: ({ element, children }: ComponentRenderProps<{ title: string }>) => (
    <View><Text accessibilityRole="header">{element.props.title}</Text>{children}</View>
  ),
  ActionButton: () => null,
  BarChart: ({ element: { props } }: ComponentRenderProps<ChartProps>) => (
    <View>
      <Text accessibilityRole="header">{props.title}</Text>
      {props.series.map(({ label, value }, index) => (
        <Text key={index}>{label} {value} {props.unit}</Text>
      ))}
    </View>
  ),
  KPI: ({ element: { props } }: ComponentRenderProps<MetricProps>) => (
    <View><Text>{props.label}</Text><Text>{props.value}</Text>{props.detail && <Text>{props.detail}</Text>}</View>
  ),
  PresentationState: ({ element: { props } }: ComponentRenderProps<FeedbackProps>) => (
    <View accessibilityLiveRegion="polite">
      <Text accessibilityRole={props.kind === "error" ? "alert" : undefined}>{props.title}</Text>
      {props.detail && <Text>{props.detail}</Text>}
    </View>
  ),
  Answer: ({ element, children }: ComponentRenderProps<{ text: string }>) => (
    <View><Text accessibilityLiveRegion="polite">{element.props.text}</Text>{children}</View>
  ),
  Stack: ({ children }: ComponentRenderProps) => <View>{children}</View>,
  Grid: ({ children }: ComponentRenderProps) => <View>{children}</View>,
  Card: ({ element, children }: ComponentRenderProps<{ title?: string; description?: string }>) => (
    <View>
      {element.props.title && <Text accessibilityRole="header">{element.props.title}</Text>}
      {element.props.description && <Text>{element.props.description}</Text>}
      {children}
    </View>
  ),
  Heading: ({ element }: ComponentRenderProps<{ text: string }>) => (
    <Text accessibilityRole="header">{element.props.text}</Text>
  ),
  StatusBadge: ({ element }: ComponentRenderProps<{ label: string }>) => <Text>{element.props.label}</Text>,
  RecordDetail: ({ element, children }: ComponentRenderProps<{ title: string; rows: { label: string; value: string }[] }>) => (
    <View>
      <Text accessibilityRole="header">{element.props.title}</Text>
      {element.props.rows.map((row, index) => (
        <View key={index}><Text>{row.label}</Text><Text>{row.value}</Text></View>
      ))}
      {children}
    </View>
  ),
  RecordTable: ({ element }: ComponentRenderProps<{ title: string; headers: string[]; rows: { id: string; cells: string[] }[] }>) => (
    <View>
      <Text accessibilityRole="header">{element.props.title}</Text>
      {element.props.rows.map((row) => (
        <View key={row.id}>
          {row.cells.map((value, column) => (
            <Text key={column}>{element.props.headers[column]} {value}</Text>
          ))}
        </View>
      ))}
    </View>
  ),
};

export function FastgenticSignedPresentation({
  spec,
  patches,
  actions,
}: {
  spec: unknown;
  patches?: unknown;
  actions?: readonly unknown[];
}) {
  const view = updateSignedPresentation(spec, patches);
  if (!view) return <Text accessibilityRole="alert">Unsupported presentation.</Text>;
  return (
    <JSONUIProvider registry={registry}>
      <Renderer spec={view} registry={registry} includeStandard={false} />
      {actions && actions.length > 0 && <Text>Open this execution on the web to take action.</Text>}
    </JSONUIProvider>
  );
}
