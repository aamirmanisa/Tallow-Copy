import {
  Body,
  Container,
  Head,
  Heading,
  Hr,
  Html,
  Preview,
  Section,
  Text,
} from "@react-email/components";
import * as React from "react";
import { container, footer, heading, main, paragraph } from "./_theme";

export interface DigestProduct {
  name: string;
  oldCents: number;
  newCents: number;
  store: string;
}

export interface ShrinkflationItem {
  name: string;
  oldSize: string;
  newSize: string;
}

interface Props {
  city?: string;
  topDrops?: DigestProduct[];
  cityDeals?: DigestProduct[];
  shrinkflation?: ShrinkflationItem[];
  stockUp?: string[];
}

const fmt = (c: number) => `$${(c / 100).toFixed(2)}`;

const sectionTitle = {
  color: "#38bdf8",
  fontSize: "16px",
  fontWeight: 700,
  margin: "20px 0 8px",
};

export default function WeeklyDigestEmail({
  city = "your city",
  topDrops = [],
  cityDeals = [],
  shrinkflation = [],
  stockUp = [],
}: Props) {
  return (
    <Html>
      <Head />
      <Preview>Your weekly HackTheCart digest</Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>This week in groceries</Heading>
          <Text style={paragraph}>
            Here's what moved on the shelves you watch in {city}.
          </Text>

          <Text style={sectionTitle}>Top 5 drops on your watchlist</Text>
          {topDrops.length === 0 ? (
            <Text style={paragraph}>No drops yet. Add more items to your watchlist.</Text>
          ) : (
            topDrops.slice(0, 5).map((p, i) => (
              <Text key={i} style={{ ...paragraph, margin: "4px 0" }}>
                • {p.name} — {fmt(p.oldCents)} → <b>{fmt(p.newCents)}</b> @ {p.store}
              </Text>
            ))
          )}

          <Hr style={{ borderColor: "#1f2a44" }} />
          <Text style={sectionTitle}>Biggest deals in {city}</Text>
          {cityDeals.map((p, i) => (
            <Text key={i} style={{ ...paragraph, margin: "4px 0" }}>
              • {p.name} — <b>{fmt(p.newCents)}</b> @ {p.store}
            </Text>
          ))}

          <Hr style={{ borderColor: "#1f2a44" }} />
          <Text style={sectionTitle}>Shrinkflation alerts</Text>
          {shrinkflation.map((s, i) => (
            <Text key={i} style={{ ...paragraph, margin: "4px 0" }}>
              ⚠ {s.name}: {s.oldSize} → {s.newSize}
            </Text>
          ))}

          <Hr style={{ borderColor: "#1f2a44" }} />
          <Text style={sectionTitle}>Next week, stock up on…</Text>
          {stockUp.map((s, i) => (
            <Text key={i} style={{ ...paragraph, margin: "4px 0" }}>
              • {s}
            </Text>
          ))}

          <Section>
            <Text style={footer}>
              HackTheCart — receipts in, honest prices out. Unsubscribe in settings.
            </Text>
          </Section>
        </Container>
      </Body>
    </Html>
  );
}
