//! Explicit operator-supplied rules for the local simulator. No filing or network I/O.
use crate::store::{StoreError, Posting, PostingSide::{Credit,Debit},parse_amount,required_text,validated_date};
use serde::{Deserialize,Serialize};
use serde_json::{Value,json};
use std::collections::HashSet;

#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    name:String, effective:String, through:String,
    supplier:String, destination:String, route:String,
    igst:Option<i64>, cgst:Option<i64>, local:Option<i64>,
    rules:Vec<Charge>,
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Charge {
    category:String, ledger:i64, rate:String, threshold:String, ceiling:String,
    expense:Option<i64>,
}
pub struct Output {
    pub lines:Vec<Posting>, pub net:i64, pub breakdown:Vec<Value>,
}
type Result<T>=std::result::Result<T,StoreError>;
fn invalid(msg:&str)->StoreError{StoreError::Invalid(msg.into())}
fn nonnegative(s:&str)->Result<i64>{
    if matches!(s.trim(),""|"0"|"0.0"|"0.00"){Ok(0)}else{parse_amount(s)}
}
fn rate(s:&str)->Result<i64>{
    let v=nonnegative(s)?;
    if v>10000{return Err(invalid("Rate cannot exceed 100%"))}
    Ok(v)
}
fn portion(base:i64,pct:i64)->i64{
    ((i128::from(base)*i128::from(pct)+5000)/10000) as i64
}
fn add(a:i64,b:i64)->Result<i64>{a.checked_add(b).ok_or_else(||invalid("Calculation overflow"))}

impl Profile {
    pub fn calculate(&self, kind:&str, date:&str, gross:i64, rows:&[(String,i64,String)], default_rate:&str)->Result<Output>{
        required_text(&self.name,"Profile name",80)?;
        if date<validated_date(&self.effective)? || (!self.through.is_empty() && date>validated_date(&self.through)?) {
            return Err(invalid("Profile is outside its effective dates"))
        }
        let payroll=kind=="Payroll";
        let purchase=kind=="Purchase";
        let mut result=Output{net:gross,lines:vec![],breakdown:vec![]};
        let mut post=|label:&str,ledger:Option<i64>,debit:bool,amount:i64|->Result<()>{
            if amount>0 {
                result.lines.push(Posting{ledger_id:ledger.ok_or_else(||invalid("Select every applicable statutory ledger"))?,
                    side:if debit{Debit}else{Credit},amount,narration:label.into(),allocations:vec![]});
            }
            Ok(())
        };
        if !payroll {
            let interstate=match self.route.as_str(){
                "domestic"=>{
                    for code in [&self.supplier,&self.destination] {
                        if code.len()!=2 || !code.bytes().all(|v|v.is_ascii_digit()) || code=="00" {
                            return Err(invalid("Supply two-digit supplier and place-of-supply codes"))
                        }
                    }
                    self.supplier!=self.destination
                },
                "igst"=>true,
                "split"=>false,
                _=>return Err(invalid("Choose a GST calculation mode"))
            };
            let (mut first,mut second)=(0,0);
            for (name,amount,override_rate) in rows {
                let pct=rate(if override_rate.is_empty(){default_rate}else{override_rate})?;
                let tax=portion(*amount,pct);
                let split=if interstate{0}else{tax/2};
                first=add(first,tax-split)?;
                second=add(second,split)?;
                result.breakdown.push(json!({"name":name,"component":if interstate{"IGST"}else{"CGST + local GST"},
                    "basis":amount.to_string(),"bps":pct,"amount":tax.to_string(),"second":split.to_string()}));
            }
            if interstate {post("IGST",self.igst,purchase,first)?}
            else{
                if first>0 && (self.cgst==self.local||self.local.is_none()){return Err(invalid("Select separate central and local GST ledgers"))}
                post("CGST",self.cgst,purchase,first)?;
                post("SGST/UTGST",self.local,purchase,second)?;
            }
            result.net=add(add(gross,first)?,second)?;
        }
        if self.rules.len()>12{return Err(invalid("Too many statutory components"))}
        let mut names=HashSet::new();
        if payroll && rows.iter().any(|r|!names.insert(r.0.trim().to_lowercase())) {
            return Err(invalid("Use one salary line per employee for a contribution calculation"))
        }
        let mut deductions=vec![0i64;rows.len()];
        let mut categories=HashSet::new();
        for rule in &self.rules {
            let label=rule.category.as_str();
            let employer=matches!(label,"Employer PF"|"Employer ESI");
            let allowed=if payroll{employer||matches!(label,"Employee PF"|"Employee ESI"|"Salary TDS"|"Professional tax")}
                else{matches!((kind,label),("Sales","TCS")|("Purchase","TDS"))};
            if !allowed || !categories.insert(label){return Err(invalid("Invalid or duplicate component for this voucher"))}
            let threshold=nonnegative(&rule.threshold)?;
            let cap=nonnegative(&rule.ceiling)?;
            let pct=rate(&rule.rate)?;
            if pct==0{return Err(invalid("Enter a positive component percentage"))}
            let mut total=0;
            for (i,(name,amount,_)) in rows.iter().enumerate(){
                if !payroll && i>0{break}
                let value=if payroll{*amount}else{gross};
                if value<threshold {continue}
                let basis=if cap>0{value.min(cap)}else{value};
                let charge=portion(basis,pct);
                total=add(total,charge)?;
                if payroll&&!employer {
                    deductions[i]=add(deductions[i],charge)?;
                    if deductions[i]>*amount{return Err(invalid("Deductions exceed employee pay"))}
                }
                result.breakdown.push(json!({"name":if payroll{name.as_str()}else{"Invoice"},"component":label,
                    "basis":basis.to_string(),"bps":pct,"amount":charge.to_string()}));
            }
            post(label,Some(rule.ledger),false,total)?;
            if employer{post(label,rule.expense,true,total)?}
            else{result.net=add(result.net,if label=="TCS"{total}else{-total})?}
        }
        if result.net<=0{return Err(invalid("Net amount must be positive"))}
        Ok(result)
    }
}

#[test]
fn rounds_to_paise(){
    assert_eq!(portion(5,1000),1);
    assert_eq!(portion(12000,1800),2160);
    assert_eq!(portion(i64::MAX,10000),i64::MAX);
}
