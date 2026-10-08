fn main() {
  let base = "https://mapdata.baytown.org/arcgis/rest/services/ArcgisOnline/BaytownLayers/MapServer/132/query"
  let where1 = "PropertyAddress%20LIKE%20'%258944%25'"
  let where2 = "PropertyAddress%20LIKE%20'%258944%25'%20AND%20PropertyCity%3D'BAYTOWN'"
  let where3 = "PropertyAddress%20LIKE%20'%25GRAND%25PARKWAY%25'%20AND%20PropertyCity%3D'BAYTOWN'"
  let where4 = "PropertyCity%3D'BAYTOWN'%20AND%20PropertyZip%20LIKE%20'77523%25'"
  let urls = [
    base + "?where=" + where1 + "&outFields=ParcelID,CurrentOwner,PropertyAddress,PropertyCity,PropertyState,PropertyZip,MailTo,MailingAddress,MailingAddress2,MailingCity,MailingState,MailingZip,County,LegalDescription,LandArea,TotalLivingArea,ExemptionType&returnGeometry=false&f=pjson",
    base + "?where=" + where2 + "&outFields=ParcelID,CurrentOwner,PropertyAddress,PropertyCity,PropertyState,PropertyZip,MailTo,MailingAddress,MailingAddress2,MailingCity,MailingState,MailingZip,County,LegalDescription,LandArea,TotalLivingArea,ExemptionType&returnGeometry=false&f=pjson",
    base + "?where=" + where3 + "&outFields=ParcelID,CurrentOwner,PropertyAddress,PropertyCity,PropertyState,PropertyZip,MailTo,MailingAddress,MailingAddress2,MailingCity,MailingState,MailingZip,County,LegalDescription,LandArea,TotalLivingArea,ExemptionType&returnGeometry=false&f=pjson",
    base + "?where=" + where4 + "&outFields=ParcelID,CurrentOwner,PropertyAddress,PropertyCity,PropertyState,PropertyZip,MailTo,MailingAddress,MailingAddress2,MailingCity,MailingState,MailingZip,County,LegalDescription,LandArea,TotalLivingArea,ExemptionType&returnGeometry=false&resultRecordCount=2000&f=pjson"
  ]
  let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_baytown_query_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
