import { describe, expect, it } from 'vitest';
import { amountInWordsINR, formatDateIN, formatINR, parseINRToPaise } from './format';

describe('Chairbook Indian formatting helpers', () => {
  it('formats paise using Indian digit grouping', () => {
    expect(formatINR(0)).toBe('₹0.00');
    expect(formatINR(150000)).toBe('₹1,500.00');
    expect(formatINR(12345650)).toBe('₹1,23,456.50');
    expect(formatINR(-50025)).toBe('-₹500.25');
  });

  it('parses INR text cleanly to integer paise', () => {
    expect(parseINRToPaise('1,500.50')).toBe(150050);
    expect(parseINRToPaise('₹6000')).toBe(600000);
    expect(parseINRToPaise('abc')).toBeNull();
  });

  it('formats ISO dates as DD-MM-YYYY', () => {
    expect(formatDateIN('2026-12-19')).toBe('19-12-2026');
    expect(formatDateIN('2026-04-01T10:30:00Z')).toBe('01-04-2026');
  });

  it('converts INR paise into Indian numbering words', () => {
    expect(amountInWordsINR(0)).toBe('Rupees Zero Only');
    expect(amountInWordsINR(245000)).toBe('Rupees Two Thousand Four Hundred Fifty Only');
    expect(amountInWordsINR(12345650)).toBe('Rupees One Lakh Twenty Three Thousand Four Hundred Fifty Six and Fifty Paise Only');
  });
});
