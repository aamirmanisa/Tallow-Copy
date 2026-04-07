import {
  Body,
  Button,
  Container,
  Head,
  Heading,
  Html,
  Preview,
  Section,
  Text,
} from "@react-email/components";
import * as React from "react";
import { button, container, footer, heading, main, paragraph } from "./_theme";

interface DroppedItem {
  name: string;
  oldCents: number;
  newCents: number;
}

interface Props {
  firstName?: string;
  droppedItems?: DroppedItem[];
  ctaUrl?: string;
}

const fmt = (c: number) => `$${(c / 100).toFixed(2)}`;

export default function WinBackEmail({
  firstName = "there",
  droppedItems = [],
  ctaUrl = "https://hackthecart.app/basket",
}: Props) {
  return (
    <Html>
      <Head />
      <Preview>We miss you — items in your basket dropped.</Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>We miss you, {firstName}.</Heading>
          <Text style={paragraph}>
            It's been a minute. While you were gone, {droppedItems.length} items
            in your basket dropped in price:
          </Text>
          <Section>
            {droppedItems.map((item, i) => {
              const pct = Math.round(
                ((item.oldCents - item.newCents) / item.oldCents) * 100,
              );
              return (
                <Text key={i} style={{ ...paragraph, margin: "6px 0" }}>
                  • <b>{item.name}</b> — {fmt(item.oldCents)} →{" "}
                  <span style={{ color: "#34d399" }}>{fmt(item.newCents)}</span>{" "}
                  ({pct}% off)
                </Text>
              );
            })}
          </Section>
          <Section style={{ textAlign: "center", margin: "28px 0" }}>
            <Button href={ctaUrl} style={button}>
              See your basket
            </Button>
          </Section>
          <Text style={footer}>
            We won't send another nudge for a while. Promise.
          </Text>
        </Container>
      </Body>
    </Html>
  );
}
