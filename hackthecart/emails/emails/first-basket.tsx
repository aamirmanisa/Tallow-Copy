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

interface Props {
  firstName?: string;
  ctaUrl?: string;
}

const RECIPES = [
  "Weeknight pasta night",
  "Sunday roast chicken",
  "Taco Tuesday",
  "Lunchbox staples",
];

export default function FirstBasketEmail({
  firstName = "there",
  ctaUrl = "https://hackthecart.app/basket/new",
}: Props) {
  return (
    <Html>
      <Head />
      <Preview>Build your first basket in 60 seconds.</Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>60 seconds. Real savings.</Heading>
          <Text style={paragraph}>
            Hey {firstName} — most people save $20-40 on their very first HackTheCart
            basket just by splitting their list across two stores instead of one.
          </Text>
          <Text style={paragraph}>Try one of these starters:</Text>
          <Section>
            {RECIPES.map((r) => (
              <Text key={r} style={{ ...paragraph, margin: "4px 0" }}>
                • {r}
              </Text>
            ))}
          </Section>
          <Section style={{ textAlign: "center", margin: "28px 0" }}>
            <Button href={ctaUrl} style={button}>
              Start a basket
            </Button>
          </Section>
          <Text style={footer}>HackTheCart — honest grocery prices.</Text>
        </Container>
      </Body>
    </Html>
  );
}
