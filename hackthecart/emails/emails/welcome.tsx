import {
  Body,
  Button,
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
import { button, container, footer, heading, main, paragraph } from "./_theme";

interface WelcomeEmailProps {
  firstName?: string;
  ctaUrl?: string;
}

export default function WelcomeEmail({
  firstName = "there",
  ctaUrl = "https://hackthecart.app/basket/new",
}: WelcomeEmailProps) {
  return (
    <Html>
      <Head />
      <Preview>Welcome to HackTheCart — your grocery prices, finally honest.</Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>Welcome to HackTheCart, {firstName}.</Heading>
          <Text style={paragraph}>
            HackTheCart tracks real grocery prices from real receipts — so you always
            know where to shop, and when shrinkflation hits the shelf.
          </Text>
          <Text style={paragraph}>
            Start with your first basket. Tell us what you buy in a normal
            week, and we'll find the cheapest combination of stores near you.
          </Text>
          <Section style={{ textAlign: "center", margin: "28px 0" }}>
            <Button href={ctaUrl} style={button}>
              Build my first basket
            </Button>
          </Section>
          <Hr style={{ borderColor: "#1f2a44" }} />
          <Text style={footer}>
            You're getting this because you signed up at hackthecart.app.
            <br />
            We'll never sell your data. Ever.
          </Text>
        </Container>
      </Body>
    </Html>
  );
}
