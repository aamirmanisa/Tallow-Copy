import {
  Body,
  Button,
  Column,
  Container,
  Head,
  Heading,
  Html,
  Img,
  Link,
  Preview,
  Row,
  Section,
  Text,
} from "@react-email/components";
import * as React from "react";
import { button, container, footer, heading, main, paragraph } from "./_theme";

interface Props {
  productName: string;
  productImage: string;
  storeName: string;
  oldPriceCents: number;
  newPriceCents: number;
  affiliateUrl: string;
  shareDiscordUrl?: string;
  shareTelegramUrl?: string;
}

const fmt = (c: number) => `$${(c / 100).toFixed(2)}`;

export default function PriceAlertEmail({
  productName,
  productImage,
  storeName,
  oldPriceCents,
  newPriceCents,
  affiliateUrl,
  shareDiscordUrl = "#",
  shareTelegramUrl = "#",
}: Props) {
  const pct = Math.round(
    ((oldPriceCents - newPriceCents) / oldPriceCents) * 100,
  );

  return (
    <Html>
      <Head />
      <Preview>
        Price drop: {productName} now {fmt(newPriceCents)} ({pct}% off)
      </Preview>
      <Body style={main}>
        <Container style={container}>
          <Heading style={heading}>Price drop on {productName}</Heading>
          <Section style={{ textAlign: "center", margin: "16px 0" }}>
            <Img
              src={productImage}
              alt={productName}
              width="280"
              style={{ borderRadius: "8px", margin: "0 auto" }}
            />
          </Section>
          <Row>
            <Column>
              <Text style={{ ...paragraph, textAlign: "center" }}>
                <span style={{ textDecoration: "line-through", color: "#94a3b8" }}>
                  {fmt(oldPriceCents)}
                </span>{" "}
                <span style={{ color: "#34d399", fontSize: "22px", fontWeight: 700 }}>
                  {fmt(newPriceCents)}
                </span>{" "}
                <span style={{ color: "#38bdf8" }}>(-{pct}%)</span>
              </Text>
              <Text style={{ ...paragraph, textAlign: "center" }}>
                at {storeName}
              </Text>
            </Column>
          </Row>
          <Section style={{ textAlign: "center", margin: "24px 0" }}>
            <Button href={affiliateUrl} style={button}>
              View at {storeName}
            </Button>
          </Section>
          <Text style={{ ...paragraph, textAlign: "center", fontSize: "13px" }}>
            <Link href={shareDiscordUrl} style={{ color: "#38bdf8" }}>
              Share to Discord
            </Link>
            {"  ·  "}
            <Link href={shareTelegramUrl} style={{ color: "#38bdf8" }}>
              Share to Telegram
            </Link>
          </Text>
          <Text style={footer}>
            You're getting this because you watch this product on HackTheCart.
          </Text>
        </Container>
      </Body>
    </Html>
  );
}
