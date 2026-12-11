"""Fixed read-only API destinations for the historical qualification inventory."""
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, build_opener, Request

HOSTS = frozenset({
    "compute.googleapis.com", "cloudresourcemanager.googleapis.com",
    "sqladmin.googleapis.com", "servicenetworking.googleapis.com",
    "cloudasset.googleapis.com", "vpcaccess.googleapis.com", "run.googleapis.com",
})


def inventory_destination(url):
    destination = urlsplit(url)
    if (destination.scheme != "https" or destination.hostname not in HOSTS
            or destination.username or destination.password
            or destination.port not in (None, 443)):
        raise ValueError("Unapproved inventory endpoint")
    return destination


def asset_service(asset_type):
    service, separator, _ = asset_type.partition("/")
    return service if separator else None


# An authenticated inventory request must never forward its bearer to a redirect.


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise ValueError("Inventory redirects are not permitted")


def open_inventory(url, headers):
    inventory_destination(url)
    return build_opener(NoRedirect()).open(Request(url, headers=headers), timeout=45)
