(() => {
  document.cookie = 'heb_store_id=680;path=/;domain=.heb.com;max-age=86400';
  document.cookie = 'heb_zip=77406;path=/;domain=.heb.com;max-age=86400';
  document.cookie = 'selectedStoreId=680;path=/;domain=.heb.com;max-age=86400';
  try {
    localStorage.setItem('selectedStore', '{"id":"680","name":"H-E-B Grand Parkway","zipCode":"77406","address":"7010 S. Fry Rd."}');
    localStorage.setItem('heb_selected_store_id', '680');
    localStorage.setItem('heb_zip_code', '77406');
  } catch(e) {}
  return 'store set to 680 (Grand Parkway 77406)';
})()
